# pack-builder image; build context = repository root (server/compose.yaml).
FROM node:24-alpine
WORKDIR /app/tools/pack-builder
COPY tools/pack-builder/package.json tools/pack-builder/package-lock.json ./
RUN npm ci --omit=dev && npm cache clean --force
COPY tools/pack-builder/src ./src
COPY schemas /app/schemas
ENV PB_SCHEMAS_DIR=/app/schemas NODE_ENV=production
USER node
ENTRYPOINT ["node", "/app/tools/pack-builder/src/cli.ts"]
