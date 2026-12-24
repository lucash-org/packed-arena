import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join, normalize } from "node:path";
import * as playwright from "playwright";

const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".mjs": "text/javascript",
  ".wasm": "application/wasm",
};

const server = createServer(async (request, response) => {
  const path = normalize(new URL(request.url, "http://localhost").pathname);
  try {
    const contents = await readFile(join(import.meta.dirname, path));
    response.writeHead(200, { "content-type": TYPES[extname(path)] ?? "application/octet-stream" });
    response.end(contents);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;

for (const name of process.argv.slice(2)) {
  const browser = await playwright[name].launch();
  for (const page of ["dist/index.html", "unbundled.html"]) {
    const tab = await browser.newPage();
    await tab.goto(`${origin}/${page}`);
    await tab.waitForSelector("body[data-result]", { state: "attached", timeout: 30_000 });
    const result = await tab.evaluate(() => document.body.dataset.result);
    if (!result.endsWith("passed")) throw new Error(`${name} ${page}: ${result}`);
    console.log(`${result}: ${name} ${browser.version()}, ${page}`);
  }
  await browser.close();
}
server.close();
