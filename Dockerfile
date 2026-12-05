FROM ghcr.io/nginx/nginx-unprivileged:1.30.7-alpine-slim@sha256:8432c57ac86f178741af2b89948bd9087cb9df1c415bc1ab4d23735c4f0e3e61 AS verified-assets
COPY --chown=101:101 .local/web-dist/ /workbench/
RUN test -s /workbench/index.html \
    && test -s /workbench/wasm/sov_time_web_bg.wasm \
    && test -s /workbench/wasm/sov_time_web.js

FROM ghcr.io/nginx/nginx-unprivileged:1.30.7-alpine-slim@sha256:8432c57ac86f178741af2b89948bd9087cb9df1c415bc1ab4d23735c4f0e3e61
COPY --chown=101:101 deploy/nginx.conf /etc/nginx/conf.d/default.conf
COPY --chown=101:101 --from=verified-assets /workbench/ /usr/share/nginx/html/workbench/
USER 101:101
EXPOSE 8080
ENTRYPOINT ["nginx", "-g", "daemon off;"]
