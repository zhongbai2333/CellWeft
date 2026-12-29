#!/usr/bin/env node
const playwright = require('playwright');
const {serve} = require('./web/harness.cjs');
const scenarios = {...require('./web/flows.cjs'), ...require('./web/edge.cjs'),
  ...require('./web/mobile.cjs'), ...require('./web/layout.cjs'), ...require('./web/responsive.cjs'),
  ...require('./web/gallery.cjs'), ...require('./web/cues.cjs'),
  ...require('./web/priorities.cjs'), ...require('./web/composition.cjs'),
  ...require('./web/baseline.cjs'), ...require('./web/navigation.cjs'), ...require('./web/overlays.cjs')};

async function main() {
  const server = await serve();
  const engines = process.argv.slice(2);
  try {
    for (const engine of engines.length ? engines : ['chromium']) {
      const browser = await playwright[engine].launch({
        headless: true,
        executablePath: engine === 'chromium' ? process.env.CHROME_BIN : undefined,
      });
      console.log(engine, browser.version(), 'axe', require('axe-core').version);
      try {
        for (const [name, run] of Object.entries(scenarios)) {
          if (process.env.CW_CASE && name !== process.env.CW_CASE) continue;
          await run(browser, server.url, engine);
          console.log('passed', name);
        }
      } finally {
        await browser.close();
      }
    }
  } finally {
    server.close();
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
