# Local dev wiki: MediaWiki 1.47.1 (the version Miraheze runs) in podman, or docker if podman is missing.
#   make dev     start the wiki, import everything, re-import on every change (needs watchexec)
#   make sync    push templates/modules (pages/), item data (DATA) and example pages (pages/seed/, only if missing) once
#   make down    stop the wiki;  make reset  delete it and its data
# Override with e.g. ENGINE=docker, PORT=8081, DATA=dumps/items.json.

ENGINE ?= $(shell command -v podman >/dev/null 2>&1 && echo podman || echo docker)
NAME   ?= cwnd-wiki
IMAGE  ?= docker.io/library/mediawiki:1.47.1
PORT   ?= 8080
DATA   ?= data/sample-items.json

# Dev-only logins: the wiki listens on 127.0.0.1 only. Never reuse these on a real wiki.
ADMIN_PASS := cwnd-dev-admin-password
# Bot passwords must be 32+ chars of [0-9a-w], or MediaWiki treats them as normal passwords.
BOT_PASS   := cwnddevbotpa55word00000000000000
export WIKI_API  := http://localhost:$(PORT)/api.php
export WIKI_USER := ImportBot@dev
export WIKI_PASS := $(BOT_PASS)

MW := $(ENGINE) exec -u www-data $(NAME) php maintenance/run.php

.PHONY: dev up install sync down reset test

dev: up sync
	@command -v watchexec >/dev/null || { echo "watchexec not found: sudo pacman -S watchexec (or cargo install watchexec-cli)"; exit 1; }
	watchexec --watch src --watch pages --watch data --watch Cargo.toml --exts rs,toml,json,wiki,lua -- $(MAKE) -s sync

up:
	@$(ENGINE) inspect $(NAME) >/dev/null 2>&1 || $(ENGINE) run -d --name $(NAME) -p 127.0.0.1:$(PORT):80 \
		-v $(NAME)-data:/var/www/data -v $(NAME)-images:/var/www/html/images -v "$(CURDIR)":/cwnd:ro \
		-e MW_CONFIG_FILE=/var/www/data/LocalSettings.php $(IMAGE) >/dev/null
	@$(ENGINE) start $(NAME) >/dev/null
	@$(ENGINE) exec $(NAME) test -f /var/www/data/LocalSettings.php || $(MAKE) -s install
	@until curl -sf "$(WIKI_API)" >/dev/null; do sleep 1; done
	@echo "wiki: http://localhost:$(PORT)  (login: Admin / $(ADMIN_PASS))"

# First run only: install into the data volume, then create the bot the importer logs in as.
install:
	$(ENGINE) exec $(NAME) chown -R www-data: /var/www/data /var/www/html/images
	$(MW) install --dbtype sqlite --dbpath /var/www/data --dbname cwnd --confpath /var/www/data \
		--server http://localhost:$(PORT) --scriptpath "" --with-extensions --pass $(ADMIN_PASS) "CWND Wiki" Admin
	$(ENGINE) exec -u www-data $(NAME) sh -c "echo \"require '/cwnd/dev/LocalSettings.dev.php';\" >> /var/www/data/LocalSettings.php"
	$(MW) createAndPromote --bot ImportBot $(ADMIN_PASS)
	$(MW) createBotPassword --appid dev \
		--grants basic,highvolume,editpage,createeditmovepage,uploadfile,uploadeditmovefile ImportBot $(BOT_PASS)

sync:
	cargo run -q -- pages
	@# a fresh dev wiki has no web traffic to run queued jobs, so run them before the data import purges its users
	$(MW) runJobs --quiet
	cargo run -q -- data $(DATA)
	@# after the data, so the example pages' first render can load it
	$(ENGINE) exec -u www-data $(NAME) sh -c 'cd /cwnd/pages && php /var/www/html/maintenance/run.php importTextFiles --bot --rc --summary "example page" seed/*.wiki'

down:
	$(ENGINE) stop $(NAME)

reset:
	$(ENGINE) rm -f $(NAME)
	$(ENGINE) volume rm -f $(NAME)-data $(NAME)-images

test:
	cargo test
