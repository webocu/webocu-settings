# =============================================================================
#  WebOCU Settings - the settings panel as a native webOS app (Rust + SDL2)
#  Everything runs in the build container: docker and make are all the host needs.
#
#  make                      list the targets
#  make build                desktop binary + TV binary + ipk -> dist/
#  make check                lint + tests + ARM build + ipk
#  make shot KEYS="R O"      simulator screenshot -> build/shot.png (no TV)
#  make deploy TV=ip         install + launch on the TV
#  make tv-info TV=ip        what the TV has (read only)
#  make clean | distclean | purge
#
#  Where things are:
#    target/        cargo builds (desktop and ARM)
#    dist/          the ipk
#    build/         SDL-webOS (sdl, sdl-src, sdl-build), the crate cache (cargo), the package
#                   staging (pkg), the TV's known_hosts, screenshots and logs
#    fixtures/      the TV's fonts for the simulator (make tv-fixtures)
#
#  Variables: TV=<address> TV_USER=root TV_PORT=22 TV_PASS=<password, else ~/.ssh keys>
#             KEYS, PREFS, NOROOT=1 (shot, sim)  K (tv-key)  WT (tv-probe)
# =============================================================================

SHELL := sh
.DEFAULT_GOAL := help
.DELETE_ON_ERROR:

ROOT     := $(patsubst %/,%,$(dir $(abspath $(lastword $(MAKEFILE_LIST)))))
IMAGE    := webocu-settings-build:1
APP_ID   := webocu.settings
BIN      := webocu-settings
VERSION  := $(shell sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
ARM      := armv7-unknown-linux-gnueabi
ARM_BIN  := target/$(ARM)/release/$(BIN)
HOST_BIN := target/release/$(BIN)
SDL_SO   := build/sdl/lib/libSDL2-2.0.so.0
IPK      := dist/$(APP_ID)_$(VERSION)_arm.ipk
STAMPS   := build/.stamps

UID_GID  := $(shell id -u):$(shell id -g)
TTY      := $(shell [ -t 0 ] && echo -it)
NDK      := /opt/arm-webos-linux-gnueabi_sdk-buildroot

# The TV. TV_PASS (optional) is handed to sshpass through the environment, never the command line.
TV       ?=
TV_USER  ?= root
TV_PORT  ?= 22
TV_PASS  ?=
JAIL_LOG := /var/palm/jail/$(APP_ID)/tmp/$(BIN).log

# Target options.
KEYS     ?=
PREFS    ?=
NOROOT   ?=
K        ?= DOWN
WT       ?= popup

# A command in the build container, as the host user, with the repo at the same path. The host's
# ~/.ssh and passwd are mounted read only so ssh finds the user and the keys; the known hosts live
# in build/.
RUN = docker run --rm $(TTY) $(EXTRA) --user $(UID_GID) \
	-v $(ROOT):$(ROOT) -w $(ROOT) \
	-e CARGO_HOME=$(ROOT)/build/cargo -e HOME=/tmp \
	-v /etc/passwd:/etc/passwd:ro -v /etc/group:/etc/group:ro \
	$(if $(wildcard $(HOME)/.ssh),-v $(HOME)/.ssh:$(HOME)/.ssh:ro) \
	-e TV=$(TV) -e TV_USER=$(TV_USER) -e TV_PORT=$(TV_PORT) $(if $(TV_PASS),-e SSHPASS) \
	-e APP_ID=$(APP_ID) -e BIN=$(BIN) \
	$(IMAGE)
export SSHPASS = $(TV_PASS)

# The cleaning targets remove as root in the container (build/ holds root-owned files), or on the
# host when there is no image.
ASROOT = $(if $(shell docker image inspect $(IMAGE) >/dev/null 2>&1 && echo y),\
	docker run --rm -v $(ROOT):$(ROOT) -w $(ROOT) $(IMAGE))

CARGO_ARM = env CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABI_LINKER=$(ROOT)/tools/arm-gcc \
	SDL_LIB=$(ROOT)/build/sdl/lib cargo
OBJDUMP = $(NDK)/bin/arm-webos-linux-gnueabi-objdump
READELF = $(NDK)/bin/arm-webos-linux-gnueabi-readelf
# The simulator: fonts from fixtures/ (make tv-fixtures) when there are some, else the image's.
SIM_ARGS = --sim $(if $(wildcard fixtures/fs),fixtures,sample) $(if $(NOROOT),--noroot)

.PHONY: arm build check clean deploy distclean fmt glyphs help host image ipk lint purge sdl shell \
	shot sim test tv-close tv-fixtures tv-info tv-install tv-key tv-launch tv-log tv-probe \
	tv-shot tv-uninstall

help: ## this list
	@grep -hE '^(# --- |[a-z][a-zA-Z0-9_-]*:.*## )' $(MAKEFILE_LIST) | awk -F':.*## ' \
		'/^# --- / { sub(/^# --- /, ""); sub(/ -+$$/, ""); printf "\n\033[4m%s\033[0m\n", $$0; next } \
		{ printf "  \033[1m%-14s\033[0m %s\n", $$1, $$2 }'

# --- environment -------------------------------------------------------------------------------

image: $(STAMPS)/image ## build the Docker image (NDK, Rust, SDL dev libraries, busybox; once)
$(STAMPS)/image: tools/Dockerfile
	docker build -t $(IMAGE) tools
	@mkdir -p $(STAMPS) && touch $@

shell: | $(STAMPS)/image ## a shell in the build container
	$(RUN) bash

# --- build -------------------------------------------------------------------------------------

arm: $(SDL_SO) | $(STAMPS)/image ## the TV binary (checks: no ARMv6 p15 barrier, NEEDED list, RPATH)
	$(RUN) sh -c '$(CARGO_ARM) build --release --target $(ARM) && \
	  ! $(OBJDUMP) -d $(ARM_BIN) | grep -q "p15," && \
	  $(READELF) -d $(ARM_BIN) | grep -E "NEEDED|RPATH|RUNPATH"'

build: host ipk ## the desktop binary, the TV binary and the package -> dist/

check: lint test arm ipk ## everything a change needs before it goes to the TV

fmt: | $(STAMPS)/image ## rustfmt the sources
	$(RUN) cargo fmt

host: | $(STAMPS)/image ## the desktop (simulator) binary
	$(RUN) cargo build --release

ipk: arm ## the package -> dist/
	$(RUN) sh tools/package.sh $(ARM_BIN) $(SDL_SO) $(VERSION)

lint: | $(STAMPS)/image ## rustfmt, clippy (desktop + ARM), sh -n on the scripts
	$(RUN) sh -c 'cargo fmt --check && cargo clippy --release --all-targets -- -D warnings && \
	  for f in pkg/scripts/*.sh tools/*.sh; do sh -n "$$f" && busybox sh -n "$$f" || exit 1; done'
	$(MAKE) --no-print-directory sdl
	$(RUN) $(CARGO_ARM) clippy --release --target $(ARM) -- -D warnings

sdl: $(SDL_SO) ## SDL-webOS 2.30.12 for the TV, with tools/sdl-webos-dock.patch -> build/sdl
$(SDL_SO): tools/build-sdl.sh tools/sdl-webos-dock.patch | $(STAMPS)/image
	$(RUN) sh tools/build-sdl.sh

test: | $(STAMPS)/image ## unit tests (desktop) and clone.sh under busybox sh and dash
	$(RUN) sh -c 'cargo test --release && sh tools/test-clone.sh "busybox sh" && sh tools/test-clone.sh dash'

# --- desktop -----------------------------------------------------------------------------------
# The simulator: the app on the desktop, the TV played by made-up answers (NOROOT=1: no root either).

shot: host ## simulator screenshot after KEYS (U D L R O B, Y=yellow, W=workers' replies, M<x>,<y> C=pointer, T<ms>) -> build/shot.png
	$(RUN) env SDL_VIDEODRIVER=offscreen SDL_RENDER_DRIVER=software \
	  $(HOST_BIN) $(SIM_ARGS) $(if $(PREFS),--prefs $(PREFS)) --shot build/shot.png $(KEYS)

sim: private EXTRA = -e DISPLAY -e WAYLAND_DISPLAY -e XDG_RUNTIME_DIR \
	-v /tmp/.X11-unix:/tmp/.X11-unix $(if $(wildcard /mnt/wslg),-v /mnt/wslg:/mnt/wslg)
sim: host ## the panel in a desktop window (arrows, Enter, Esc = Back, M = yellow, R = relaunch)
	$(RUN) $(HOST_BIN) $(SIM_ARGS) --prefs $(if $(PREFS),$(PREFS),build/sim-settings.json)

# --- assets ------------------------------------------------------------------------------------

glyphs: | $(STAMPS)/image ## re-render assets/icon-*.png from assets/svg (80px, white)
	@mkdir -p build
	$(RUN) sh tools/glyphs.sh

# --- TV ----------------------------------------------------------------------------------------
# Over ssh as TV_USER (tools/tv.sh). tv-fixtures, tv-info and tv-log only read; the others change
# the TV.

define need_tv
	@[ -n "$(TV)" ] || { echo "Set TV=<address> (and TV_PASS=... if the TV has no key of yours)"; exit 1; }
endef

deploy: ipk ## build, close, install + launch the ipk
	$(need_tv)
	$(RUN) sh tools/tv.sh install $(IPK) build/pkg/$(APP_ID)/$(BIN)
	$(RUN) sh tools/tv.sh launch '{}'

tv-close: | $(STAMPS)/image ## close the app
	$(need_tv)
	$(RUN) sh tools/tv.sh close

tv-fixtures: | $(STAMPS)/image ## LG's fonts -> fixtures/ for the simulator (read only)
	$(need_tv)
	$(RUN) sh tools/tv.sh fixtures

tv-info: | $(STAMPS)/image ## what the TV has: firmware, fonts, libraries, jail, app manager (read only)
	$(need_tv)
	$(RUN) sh tools/tv.sh info

tv-install: | $(STAMPS)/image ## install the ipk in dist/ without building
	$(need_tv)
	$(RUN) sh tools/tv.sh install $(IPK) build/pkg/$(APP_ID)/$(BIN)

tv-key: | $(STAMPS)/image ## press a remote key K=UP|DOWN|LEFT|RIGHT|ENTER|BACK
	$(need_tv)
	$(RUN) sh tools/tv.sh key $(K)

tv-launch: | $(STAMPS)/image ## start the app, or bring the running one back (relaunch)
	$(need_tv)
	$(RUN) sh tools/tv.sh launch '{}'

tv-log: | $(STAMPS)/image ## the app's log and the last clone's on the TV (read only)
	$(need_tv)
	$(RUN) sh tools/tv.sh log $(JAIL_LOG)

tv-probe: | $(STAMPS)/image ## close, then start with the probe log and window type WT=popup|overlay|card
	$(need_tv)
	$(RUN) sh tools/tv.sh close
	$(RUN) sh tools/tv.sh launch '{"probe":true,"windowType":"$(WT)"}'

tv-shot: | $(STAMPS)/image ## screenshot of the TV -> build/tv.jpg (writes a file in the TV's /tmp)
	$(need_tv)
	$(RUN) sh tools/tv.sh shot build/tv.jpg

tv-uninstall: | $(STAMPS)/image ## remove the app from the TV (APP_ID=<id> for a copy)
	$(need_tv)
	$(RUN) sh tools/tv.sh uninstall

# --- cleaning ----------------------------------------------------------------------------------

clean: ## remove target/, dist/, build/pkg and build/'s loose files (keeps SDL, the crate cache, fixtures/)
	$(ASROOT) rm -rf target dist
	[ ! -d build ] || $(ASROOT) find build -mindepth 1 -maxdepth 1 \
		! -name .stamps ! -name cargo ! -name known_hosts ! -name 'sdl' ! -name 'sdl-*' -exec rm -rf {} +

distclean: clean ## also all of build/ (SDL-webOS and the crate cache are rebuilt on the next make)
	$(ASROOT) rm -rf build

purge: distclean ## also fixtures/ and the Docker image
	$(ASROOT) rm -rf fixtures
	-docker image rm $(IMAGE)
