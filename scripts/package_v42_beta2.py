#!/usr/bin/env python3
"""Create a V42 Beta 2 archive from the public Beta 1 package and current sources."""
import argparse
import copy
import hashlib
from pathlib import Path, PurePosixPath
import re
import shutil
import zipfile

BASE_NAME = "DEM42-Beta-Privada-1.zip"
OUTPUT_NAME = "DEM42-Beta-Privada-2.zip"
BASE_SHA256 = "45f65a08ef7188b5e37e33da87f72834cc1a1f15301f5a1ebbd82485e074efbd"
BASE_MANIFEST_SHA256 = "28ca801795d7c6a57f295e4dadefaa5e41224454b7158516c2552dd083dc382e"
ANDROID_INTERPRETER = b"/system/bin/linker64"
CHUNK_SIZE = 1024 * 1024


def digest(data):
    return hashlib.sha256(data).hexdigest()


def file_digest(path):
    value = hashlib.sha256()
    with Path(path).open("rb") as stream:
        for chunk in iter(lambda: stream.read(CHUNK_SIZE), b""):
            value.update(chunk)
    return value.hexdigest()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def safe_name(name):
    path = PurePosixPath(name)
    require(not path.is_absolute() and ".." not in path.parts and "\\" not in name,
            f"Unsafe archive path: {name}")
    return path.as_posix()


def read_manifest(data, strip_prefix=False):
    entries = {}
    for line in data.decode("utf-8").splitlines():
        parts = line.split(None, 1)
        require(len(parts) == 2 and re.fullmatch(r"[0-9a-f]{64}", parts[0]),
                "Invalid checksum manifest")
        name = parts[1]
        if strip_prefix and name.startswith("./"):
            name = name[2:]
        name = safe_name(name)
        require(name not in entries, f"Duplicate checksum entry: {name}")
        entries[name] = parts[0]
    require(entries, "Empty checksum manifest")
    return entries


def verify_source_archive(path):
    with zipfile.ZipFile(path) as archive:
        names = [safe_name(info.filename) for info in archive.infolist() if not info.is_dir()]
        require(len(names) == len(set(names)), "Duplicate source archive entry")
        require("SHA256SUMS.txt" in names, "Source archive has no SHA256SUMS.txt")
        checksums = read_manifest(archive.read("SHA256SUMS.txt"), strip_prefix=True)
        source_names = set(names) - {"SHA256SUMS.txt"}
        require(set(checksums) == source_names, "Source manifest does not match its archive")
        files = {}
        for name, expected in checksums.items():
            data = archive.read(name)
            require(digest(data) == expected, f"Source checksum mismatch: {name}")
            files[name] = data
        files["SHA256SUMS.txt"] = archive.read("SHA256SUMS.txt")
        return files


def verify_base_archive(path, expected_archive_sha256=BASE_SHA256,
                        expected_manifest_sha256=BASE_MANIFEST_SHA256):
    if expected_archive_sha256:
        require(file_digest(path) == expected_archive_sha256, "Beta 1 archive checksum mismatch")
    with zipfile.ZipFile(path) as archive:
        names = [safe_name(info.filename) for info in archive.infolist() if not info.is_dir()]
        require(len(names) == len(set(names)), "Duplicate Beta 1 archive entry")
        required = {"dem", "abrir.sh", "iniciar.sh", "SHA256SUMS", "libonnxruntime.so"}
        require(required <= set(names), "Beta 1 archive is missing required files")
        manifest = archive.read("SHA256SUMS")
        manifest_hash = digest(manifest)
        if expected_manifest_sha256:
            require(manifest_hash == expected_manifest_sha256, "Beta 1 manifest checksum mismatch")
        checksums = read_manifest(manifest)
        require(set(checksums) <= set(names), "Beta 1 manifest references missing files")
        for name, expected in checksums.items():
            require(digest(archive.read(name)) == expected, f"Beta 1 checksum mismatch: {name}")
        return archive.namelist(), manifest, checksums


def verify_android_binary(data):
    require(
        len(data) > 64
        and data[:4] == b"\x7fELF"
        and data[4:6] == b"\x02\x01"
        and int.from_bytes(data[18:20], "little") == 183
        and ANDROID_INTERPRETER in data[:4096],
        "The executable is not an Android ARM64 binary",
    )


def replace_once(data, old, new, label):
    count = data.count(old)
    require(count == 1, f"Expected one {label} marker, found {count}")
    return data.replace(old, new, 1)


def update_manifest(data, replacements):
    lines = []
    seen = set()
    for line in data.decode("utf-8").splitlines():
        parts = line.split(None, 1)
        require(len(parts) == 2, "Invalid Beta 1 checksum line")
        checksum, name = parts
        name = safe_name(name)
        require(name not in seen, f"Duplicate Beta 1 checksum entry: {name}")
        seen.add(name)
        lines.append(f"{replacements.get(name, checksum)}  {name}")
    require({"dem", "abrir.sh"} <= seen, "Beta 1 manifest omits its executable or launcher")
    return ("\n".join(lines) + "\n").encode("utf-8")


def make_package(base_path, source_path, binary_path, output_path,
                 expected_base_sha256=BASE_SHA256,
                 expected_manifest_sha256=BASE_MANIFEST_SHA256):
    base_path = Path(base_path)
    output_path = Path(output_path)
    binary = Path(binary_path).read_bytes()
    verify_android_binary(binary)
    _base_names, old_manifest, old_checksums = verify_base_archive(
        base_path, expected_base_sha256, expected_manifest_sha256
    )
    source_files = verify_source_archive(source_path)

    new_dem_hash = digest(binary)
    with zipfile.ZipFile(base_path) as base:
        launcher = base.read("abrir.sh")
        old_dem_hash = old_checksums["dem"]
        new_launcher = replace_once(
            launcher,
            f"{old_dem_hash}  dem".encode(),
            f"{new_dem_hash}  dem".encode(),
            "launcher executable checksum",
        )
        new_launcher_hash = digest(new_launcher)
        new_manifest = update_manifest(
            old_manifest, {"dem": new_dem_hash, "abrir.sh": new_launcher_hash}
        )
        old_manifest_hash = digest(old_manifest)
        new_manifest_hash = digest(new_manifest)
        installer = base.read("iniciar.sh")
        installer = replace_once(
            installer,
            old_manifest_hash.encode(),
            new_manifest_hash.encode(),
            "installer manifest checksum",
        )
        installer = replace_once(
            installer,
            old_checksums["abrir.sh"].encode(),
            new_launcher_hash.encode(),
            "installed launcher checksum",
        )
        archive_name = BASE_NAME.encode()
        require(archive_name in installer, "Installer does not identify the Beta 1 archive")
        installer = installer.replace(archive_name, OUTPUT_NAME.encode())
        installer = installer.replace(
            b"Revisa DEM42-Beta-Privada-1.zip.",
            b"Revisa DEM42-Beta-Privada-2.zip.",
        )

        replacements = {
            "dem": binary,
            "abrir.sh": new_launcher,
            "iniciar.sh": installer,
            "SHA256SUMS": new_manifest,
        }
        base_infos = {
            safe_name(info.filename): info
            for info in base.infolist()
            if not info.is_dir() and not info.filename.startswith("codigo/")
        }
        require(set(replacements) <= set(base_infos), "Beta 1 archive structure changed")
        combined_names = set(base_infos) | {f"codigo/{name}" for name in source_files}
        require(len(combined_names) == len(base_infos) + len(source_files),
                "Source files overlap the Beta 1 package")

        output_path.parent.mkdir(parents=True, exist_ok=True)
        temporary = output_path.with_name(output_path.name + ".tmp")
        try:
            with zipfile.ZipFile(
                temporary, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=1
            ) as result:
                for name in sorted(base_infos):
                    info = copy.copy(base_infos[name])
                    data = replacements.get(name)
                    if data is not None:
                        with result.open(info, "w", force_zip64=True) as target:
                            target.write(data)
                    else:
                        with base.open(base_infos[name]) as source, result.open(
                            info, "w", force_zip64=True
                        ) as target:
                            shutil.copyfileobj(source, target, CHUNK_SIZE)
                for name in sorted(source_files):
                    info = zipfile.ZipInfo(f"codigo/{name}", (2026, 12, 30, 0, 0, 0))
                    info.compress_type = zipfile.ZIP_DEFLATED
                    info.create_system = 3
                    info.external_attr = (0o100644 << 16)
                    with result.open(info, "w", force_zip64=True) as target:
                        target.write(source_files[name])
            with zipfile.ZipFile(temporary) as result:
                require(result.testzip() is None, "The Beta 2 archive failed its CRC check")
                require(result.read("dem") == binary, "The packaged executable changed")
                require(result.read("abrir.sh") == new_launcher, "The launcher changed")
                require(result.read("SHA256SUMS") == new_manifest, "The root manifest changed")
                require(result.read("iniciar.sh") == installer, "The installer changed")
                require(result.read("codigo/SHA256SUMS.txt") == source_files["SHA256SUMS.txt"],
                        "The embedded source manifest changed")
                for name, expected in read_manifest(new_manifest).items():
                    require(digest(result.read(name)) == expected,
                            f"Beta 2 checksum mismatch: {name}")
            temporary.replace(output_path)
        except BaseException:
            temporary.unlink(missing_ok=True)
            raise

    sidecar = Path(f"{output_path}.sha256")
    sidecar.write_text(f"{file_digest(output_path)}  {output_path.name}\n")
    return output_path, sidecar


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", required=True, type=Path, help="Verified V42 Beta 1 ZIP")
    parser.add_argument("--sources", required=True, type=Path, help="Verified current source ZIP")
    parser.add_argument("--binary", required=True, type=Path, help="Android ARM64 DEM executable")
    parser.add_argument("--output", required=True, type=Path, help="V42 Beta 2 ZIP output")
    args = parser.parse_args()
    result, checksum = make_package(args.base, args.sources, args.binary, args.output)
    print(file_digest(result), result)
    print(checksum.read_text().strip())


if __name__ == "__main__":
    main()
