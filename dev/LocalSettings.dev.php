<?php
// Loaded after the generated LocalSettings.php of the local dev wiki (see justfile).
// Brings it close to a Miraheze wiki: MediaWiki 1.47, Vector 2022, uploads on.
// The installer already loads every extension bundled with MediaWiki (--with-extensions);
// Miraheze-only ones (TemplateStylesExtender, DynamicPageList4, ...) are not available here.

$wgEnableUploads = true;
$wgDefaultSkin = 'vector-2022';
$wgShowExceptionDetails = true;
// The installer picks APCu, which is per-process: edits from maintenance scripts (just sync) would never
// clear the web server's cached modules and templates. The database cache is shared by both.
$wgMainCacheType = CACHE_DB;
