// The engine worker: loads garnish-engine-web, opens the browser's GPU, then answers the page's
// requests ({id, request, spec}) one at a time with {id, result} or {id, error}. Built next to its
// module by app/garnish-app-web/build.sh.
import init, { start, pipeline_order } from "./garnish_engine_web.js";

await init();
let ready = start().then(
  () => null,
  (e) => String(e),
);

self.onmessage = async (e) => {
  const { id, request, spec } = e.data;
  const failed = await ready;
  try {
    if (failed) throw new Error(`the engine did not start: ${failed}`);
    switch (request) {
      case "pipeline_order":
        self.postMessage({ id, result: pipeline_order(spec) });
        break;
      default:
        throw new Error(`unknown request ${request}`);
    }
  } catch (error) {
    self.postMessage({ id, error: String(error) });
  }
};
