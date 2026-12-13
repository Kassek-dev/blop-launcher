# blop-hub image (ADR-0009); build context = repository root (server/compose.yaml). No runtime npm dependencies.
FROM node:24-alpine
WORKDIR /app
COPY server/hub/package.json ./
COPY server/hub/src ./src
RUN mkdir -p /data && chown node:node /data
ENV NODE_ENV=production HUB_DATA=/data HUB_PORT=8080
USER node
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s CMD wget -qO- http://127.0.0.1:8080/healthz || exit 1
CMD ["node", "src/main.ts"]
