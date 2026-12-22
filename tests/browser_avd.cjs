const { _android: android } = require('playwright');
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const fs = require('node:fs');

(async () => {
  const [device] = await android.devices();
  assert(device, 'AVD no disponible');
  const report = { environment: 'Chrome en Android completo', checks: {} };
  try {
    const context = await device.launchBrowser({ args: ['--no-first-run'], acceptDownloads: true });
    try {
      const page = await context.newPage();
      page.setDefaultTimeout(15000);
      await page.goto(process.env.DEM_STUDIO_URL);
      await page.locator('#liveBadge').waitFor({ state: 'visible' });
      const submit = async query => {
        await page.locator('#prompt').fill(query);
        await page.locator('#send').click();
      };
      try {
        const client = await context.newCDPSession(page);
        await client.send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: '/sdcard/Download' });
        const name = process.env.DEM_FIXTURE_NAME;
        await submit(':exportar');
        await page.locator('.devicePanel select').selectOption(name);
        await page.getByRole('button', { name: 'Revisar archivo' }).click();
        await page.getByRole('link', { name: 'Guardar copia' }).click();
        let copied;
        for (let i = 0; i < 20; i++) {
          try {
            copied = execFileSync('adb', ['exec-out', 'cat', '/sdcard/Download/' + name],
                                  {timeout: 3000, stdio:['ignore','pipe','ignore']}).toString();
            if (copied === process.env.DEM_FIXTURE_CONTENT) break;
          } catch {}
          await new Promise(resolve => setTimeout(resolve, 250));
        }
        assert.equal(copied, process.env.DEM_FIXTURE_CONTENT);
        report.checks['52'] = 'Archivo verificado byte a byte en Download de Android.';
        await page.locator('#close').tap();
      } catch (err) {
        report.checks['52'] = 'fallo: ' + String(err.message).split('\n')[0];
        if (await page.locator('#sheet').isVisible()) await page.locator('#close').tap();
      }
      await submit(process.env.DEM_THEME_PROMPT);
      await page.locator('#labActivate').tap({timeout: 30000});
      const button = page.locator('[data-dem-module="tema-claro-oscuro"]').getByRole('button', { name:'Tema' });
      for (const [pressed, color] of [['true','rgb(247, 245, 239)'], ['false','rgb(16, 23, 34)']]) {
        await button.tap();
        await page.waitForFunction(({pressed, color}) => {
          const rendered = document.querySelector('[data-dem-module="tema-claro-oscuro"]');
          const button = rendered?.shadowRoot?.querySelector('button') || rendered?.querySelector('button');
          return button?.getAttribute('aria-pressed') === pressed
            && getComputedStyle(document.documentElement).backgroundColor === color;
        }, {pressed,color});
      }
      report.checks['53'] = 'Módulo activado por laboratorio; dos toques y ambos colores comprobados.';
    } finally {
      await context.close();
    }
  } finally {
    await device.close();
    fs.writeFileSync('studio-avd.json', JSON.stringify(report, null, 2) + '\n');
  }
  assert(!String(report.checks['52']).startsWith('fallo:'));
})().catch(error => { console.error(String(error.message).split('\n')[0]); process.exitCode = 1; });
