# syntax=docker/dockerfile:1

FROM golang:1.25-alpine AS build
WORKDIR /src
RUN apk add --no-cache ca-certificates
COPY go.mod go.sum ./
RUN go mod download
COPY . .
RUN CGO_ENABLED=0 GOOS=linux go build -trimpath -ldflags="-s -w" -o /out/manja .

FROM alpine:3.22
RUN apk add --no-cache ca-certificates tzdata \
    && addgroup -S manja \
    && adduser -S -G manja -h /app manja
WORKDIR /app
COPY --from=build /out/manja /usr/local/bin/manja
USER manja
EXPOSE 8080
HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=3 \
    CMD wget -qO- http://127.0.0.1:8080/healthz || exit 1
ENTRYPOINT ["manja"]
CMD ["serve"]
