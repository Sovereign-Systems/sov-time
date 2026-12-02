FROM nginxinc/nginx-unprivileged:1.28-alpine@sha256:7377697a821c131a924a7105fafbe7414db4e9fcc77a6f08f776f33f141ec3f8 AS verified-assets
COPY --chown=101:101 .local/web-dist/ /workbench/
RUN test -s /workbench/index.html \
    && test -s /workbench/wasm/sov_time_web_bg.wasm \
    && test -s /workbench/wasm/sov_time_web.js

FROM nginxinc/nginx-unprivileged:1.28-alpine@sha256:7377697a821c131a924a7105fafbe7414db4e9fcc77a6f08f776f33f141ec3f8
COPY --chown=101:101 deploy/nginx.conf /etc/nginx/conf.d/default.conf
COPY --chown=101:101 --from=verified-assets /workbench/ /usr/share/nginx/html/workbench/
USER 101:101
EXPOSE 8080
ENTRYPOINT ["nginx", "-g", "daemon off;"]
