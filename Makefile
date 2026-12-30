.PHONY: build run test fmt vet migrate seed docker-up docker-down

build:
	go build -o bin/manja .

run:
	go run . serve -seed-demo

test:
	go test ./...

fmt:
	gofmt -w .

vet:
	go vet ./...

migrate:
	go run . migrate

seed:
	go run . seed-demo

docker-up:
	docker compose up --build

docker-down:
	docker compose down
