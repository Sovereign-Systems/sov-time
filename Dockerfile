FROM ghcr.io/nginx/nginx-unprivileged:1.30.8-alpine-slim@sha256:bb9e3d088ffe714630d4b7bc8f76dd27dd905b24c4436819069555db5fd81e00 AS verified-assets
COPY --chown=101:101 .local/web-dist/ /workbench/
RUN test -s /workbench/index.html \
    && test -s /workbench/wasm/sov_time_web_bg.wasm \
    && test -s /workbench/wasm/sov_time_web.js

FROM ghcr.io/nginx/nginx-unprivileged:1.30.8-alpine-slim@sha256:bb9e3d088ffe714630d4b7bc8f76dd27dd905b24c4436819069555db5fd81e00
COPY --chown=101:101 deploy/nginx.conf /etc/nginx/conf.d/default.conf
COPY --chown=101:101 --from=verified-assets /workbench/ /usr/share/nginx/html/workbench/
USER 101:101
EXPOSE 8080
ENTRYPOINT ["nginx", "-g", "daemon off;"]
