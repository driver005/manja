CARGO := cargo +1.100.0
PACKAGE := abi

.PHONY: all check build test fmt header check-c clean

all: check

check:
	$(CARGO) check --workspace

build:
	$(CARGO) build --workspace

test:
	$(CARGO) test --workspace

fmt:
	$(CARGO) fmt --all

header:
	$(CARGO) check -p $(PACKAGE)

check-c: header
	printf '#include "abi.h"\nint main(void) { return 0; }\n' | cc -x c -std=c99 -fsyntax-only -Isrc/abi/include -

clean:
	$(CARGO) clean
