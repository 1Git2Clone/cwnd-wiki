# Local dev wiki: MediaWiki 1.47.1 (the version Miraheze runs) in podman, or docker if podman is missing.
# `just --list` shows the recipes. Override settings with e.g. `just port=8081 dev` or PORT=8081 in the environment.

engine := env("ENGINE", `command -v podman >/dev/null 2>&1 && echo podman || echo docker`)
name := env("NAME", "cwnd-wiki")
image := env("IMAGE", "docker.io/library/mediawiki:1.47.1")
port := env("PORT", "8080")
data := env("DATA", "data/sample-items.json")

# Dev-only logins: the wiki listens on 127.0.0.1 only. Never reuse these on a real wiki.
admin_pass := "cwnd-dev-admin-password"
# Bot passwords must be 32+ chars of [0-9a-w], or MediaWiki treats them as normal passwords.
bot_pass := "cwnddevbotpa55word00000000000000"

export WIKI_API := "http://localhost:" + port + "/api.php"
export WIKI_USER := "ImportBot@dev"
export WIKI_PASS := bot_pass

mw := engine + " exec -u www-data " + name + " php maintenance/run.php"
# for recipes that call other recipes from the shell, keeping any overrides
just := "just --justfile " + quote(justfile()) + " engine=" + quote(engine) + " name=" + quote(name) + " image=" + quote(image) + " port=" + quote(port) + " data=" + quote(data)

# Start the wiki, import everything, re-import on every change (needs watchexec)
dev: up sync
    @command -v watchexec >/dev/null || { echo "watchexec not found: sudo pacman -S watchexec (or cargo install watchexec-cli)"; exit 1; }
    watchexec --watch src --watch pages --watch data --watch Cargo.toml --exts rs,toml,json,wiki,lua -- {{ just }} sync

# Start the wiki, installing it on the first run
up:
    @{{ engine }} inspect {{ name }} >/dev/null 2>&1 || {{ engine }} run -d --name {{ name }} -p 127.0.0.1:{{ port }}:80 \
        -v {{ name }}-data:/var/www/data -v {{ name }}-images:/var/www/html/images -v {{ quote(justfile_directory()) }}:/cwnd:ro \
        -e MW_CONFIG_FILE=/var/www/data/LocalSettings.php {{ image }} >/dev/null
    @{{ engine }} start {{ name }} >/dev/null
    @{{ engine }} exec {{ name }} test -f /var/www/data/LocalSettings.php || {{ just }} install
    @until curl -sf "$WIKI_API" >/dev/null; do sleep 1; done
    @echo "wiki: http://localhost:{{ port }}  (login: Admin / {{ admin_pass }})"

# First run only: install into the data volume, then create the bot the importer logs in as
[private]
install:
    {{ engine }} exec {{ name }} chown -R www-data: /var/www/data /var/www/html/images
    {{ mw }} install --dbtype sqlite --dbpath /var/www/data --dbname cwnd --confpath /var/www/data \
        --server http://localhost:{{ port }} --scriptpath "" --with-extensions --pass {{ admin_pass }} "CWND Wiki" Admin
    {{ engine }} exec -u www-data {{ name }} sh -c "echo \"require '/cwnd/dev/LocalSettings.dev.php';\" >> /var/www/data/LocalSettings.php"
    {{ mw }} createAndPromote --bot ImportBot {{ admin_pass }}
    {{ mw }} createBotPassword --appid dev \
        --grants basic,highvolume,editpage,createeditmovepage,uploadfile,uploadeditmovefile ImportBot {{ bot_pass }}

# Push templates/modules (pages/), item data (data) and example pages (pages/seed/, only if missing) once
sync:
    cargo run -q -- pages
    @# a fresh dev wiki has no web traffic to run queued jobs, so run them before the data import purges its users
    {{ mw }} runJobs --quiet
    cargo run -q -- data {{ data }}
    @# after the data, so the example pages' first render can load it
    {{ engine }} exec -u www-data {{ name }} sh -c 'cd /cwnd/pages && php /var/www/html/maintenance/run.php importTextFiles --bot --rc --summary "example page" seed/*.wiki'

# Stop the wiki
down:
    {{ engine }} stop {{ name }}

# Delete the wiki and its data
reset:
    {{ engine }} rm -f {{ name }}
    {{ engine }} volume rm -f {{ name }}-data {{ name }}-images

# Run the Rust tests
test:
    cargo test
