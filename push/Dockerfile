FROM --platform=$BUILDPLATFORM oven/bun:1.4.5-alpine AS ui
RUN apk add --no-cache nodejs
WORKDIR /app
COPY console/package.json console/bun.lock ./
RUN bun install --frozen-lockfile
COPY console ./
RUN bun run check && bun test && bun run build

FROM --platform=$BUILDPLATFORM oven/bun:1.4.5-alpine AS checks
WORKDIR /source/push
COPY push/package.json push/bun.lock ./
RUN bun install --frozen-lockfile
COPY console/src/lib/types ../console/src/lib/types
COPY push/*.ts push/tsconfig.json ./
RUN bun run check && bun test

FROM oven/bun:1.4.5-alpine
WORKDIR /app
COPY push/package.json push/bun.lock ./
RUN bun install --production --frozen-lockfile
COPY --from=checks /source/push/*.ts ./
COPY --from=ui /app/build /console
USER bun
CMD ["bun", "server.ts"]
