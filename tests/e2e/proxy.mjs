// Stands in for Traefik with "stripprefix": removes the prefix from the path and
// names it in X-Forwarded-Prefix.
//
// Usage: node proxy.mjs <listen host:port> <target host:port> <prefix>

import http from "node:http";

const [listen, target, prefix] = process.argv.slice(2);
const [host, port] = listen.split(":");

http
  .createServer((request, response) => {
    if (!request.url.startsWith(`${prefix}/`)) {
      response.writeHead(404).end();
      return;
    }
    const upstream = http.request(
      `http://${target}${request.url.slice(prefix.length)}`,
      { method: request.method, headers: { ...request.headers, "x-forwarded-prefix": prefix } },
      (answer) => {
        response.writeHead(answer.statusCode, answer.headers);
        answer.pipe(response);
      },
    );
    upstream.on("error", () => response.writeHead(502).end());
    request.pipe(upstream);
  })
  .listen(Number(port), host);
