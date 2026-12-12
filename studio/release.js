'use strict';
// El servidor y la terminal comparten la versión de Cargo.
window.DemRelease = Object.freeze({
  tag(version) { return version ? 'v' + String(version).replace(/^v/, '') : ''; },
  label(version) { return version ? 'DEM ' + this.tag(version) : 'DEM'; }
});
