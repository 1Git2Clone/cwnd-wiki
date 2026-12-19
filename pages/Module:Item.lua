-- Renders item data from Module:Items/data.json.
-- That page is written by the importer bot (cargo run -- data ...); don't edit it by hand.
-- Each function takes the item name as the template's first argument, defaulting to the page title.
-- Data the game doesn't provide is left out (infobox) or shown as "—" (tables), and pages with gaps
-- land in Category:Items with missing data so they can be fixed in the game itself.
local p = {}

local MISSING_CAT = '[[Category:Items with missing data]]'
-- Infobox fields every item should have; the rest (tier, passive, ...) don't apply to every item.
local EXPECTED = { 'image', 'type', 'lore', 'summary' }

local function getItem(frame)
	local name = frame:getParent().args[1]
	if not name or name == '' then
		name = mw.title.getCurrentTitle().text
	end
	return mw.loadJsonData('Module:Items/data.json')[name], name
end

local function missing(name)
	return '<strong class="error">No item data for "' .. name .. '".</strong>[[Category:Items without data]]'
end

local function wikitable(header, rows)
	local out = { '{| class="wikitable"', '! ' .. table.concat(header, ' !! ') }
	for _, row in ipairs(rows) do
		table.insert(out, '|-')
		table.insert(out, '| ' .. table.concat(row, ' || '))
	end
	table.insert(out, '|}')
	return table.concat(out, '\n')
end

local function dash(v)
	if v == nil then
		return '—'
	end
	return tostring(v)
end

-- The item page layout, like a trait every item page implements: the infobox and an intro, then these
-- sections in this order, each starting with its data template (the fixed part); the rest of each section is free.
-- Other sections may go anywhere. Pages that break it are listed in LAYOUT_CAT; Template:Item preload holds the layout.
local LAYOUT_CAT = '[[Category:Item pages not following the layout]]'
local LAYOUT = {
	{ 'Stats', 'Item stats' },
	{ 'Abilities', 'Item abilities' },
	{ 'Notes' },
}

-- "item stats" matches {{Item stats}}, {{item_stats|X}}, ...
local function startsWithTemplate(text, name)
	local first = mw.text.trim(text):match('^{{%s*([^|}]-)%s*[|}]')
	return first ~= nil and first:gsub('_', ' '):lower() == name:lower()
end

local function layoutProblems(content)
	content = '\n' .. content:gsub('<!%-%-.-%-%->', '') .. '\n'
	local problems, sections = {}, {}
	-- level-2 headings, each with the text up to the next one
	for s, title, e in content:gmatch('()\n==%s*([^=\n][^\n]-)%s*==[ \t]*()\n') do
		table.insert(sections, { title = title, head = s, start = e })
	end
	local intro = content:sub(1, sections[1] and sections[1].head or #content)
	intro = intro:gsub('{{%s*[Ii]tem%s*[|}][^\n]*', '')
	if mw.text.trim(intro) == '' then
		table.insert(problems, 'no intro under the infobox')
	end
	for i, sec in ipairs(sections) do
		sec.body = content:sub(sec.start, sections[i + 1] and sections[i + 1].head or #content)
	end
	local at = 0
	for _, want in ipairs(LAYOUT) do
		local found
		for i = at + 1, #sections do
			if sections[i].title == want[1] then
				found = i
				break
			end
		end
		if not found then
			table.insert(problems, 'no "' .. want[1] .. '" section (in this order: Stats, Abilities, Notes)')
		else
			at = found
			if want[2] and not startsWithTemplate(sections[found].body, want[2]) then
				table.insert(problems, '"' .. want[1] .. '" must start with {{' .. want[2] .. '}}')
			end
		end
	end
	return problems
end

function p.infobox(frame)
	local item, name = getItem(frame)
	if not item then
		return missing(name)
	end
	local out = {
		'{| class="wikitable" style="float:right; width:260px; margin:0 0 1em 1em; text-align:center"',
		'! colspan="2" style="font-size:120%" | ' .. name,
	}
	local function row(cell)
		table.insert(out, '|-')
		table.insert(out, cell)
	end
	if item.image then
		row('| colspan="2" | [[File:' .. item.image .. '|200px]]')
	end
	if item.summary then
		row('| colspan="2" | ' .. item.summary)
	end
	-- tiers link to their section on the Tiers page
	local tier = item.tier and ('[[Tiers#' .. item.tier .. '|' .. item.tier .. ']]')
	for _, f in ipairs({ { 'Type', item.type }, { 'Tier', tier }, { 'Obtained from', item.source }, { 'Passive', item.passive } }) do
		if f[2] then
			row('! ' .. f[1] .. '\n| ' .. tostring(f[2]))
		end
	end
	if item.lore then
		row("| colspan=\"2\" | ''" .. item.lore .. "''")
	end
	table.insert(out, '|}[[Category:Items]]')
	if item.type then
		table.insert(out, '[[Category:' .. item.type .. ']]')
	end
	if item.tier then
		table.insert(out, '[[Category:' .. item.tier .. ' tier]]')
	end
	-- only check the layout on the item's own page, not where the infobox is shown for another item
	local title = mw.title.getCurrentTitle()
	if title.namespace == 0 and title.text == name then
		local problems = layoutProblems(title:getContent() or '')
		if #problems > 0 then
			table.insert(out, '<div class="error">This page doesn\'t follow the item page layout ([[Template:Item preload]]): '
				.. table.concat(problems, '; ') .. '.</div>' .. LAYOUT_CAT)
		end
	end
	for _, f in ipairs(EXPECTED) do
		if item[f] == nil then
			table.insert(out, MISSING_CAT)
			break
		end
	end
	return table.concat(out, '\n')
end

function p.stats(frame)
	local item, name = getItem(frame)
	if not item then
		return missing(name)
	end
	local rows = {}
	for _, pair in ipairs(item.stats) do
		table.insert(rows, { pair[1], tostring(pair[2]) })
	end
	-- not #item.stats: the length operator doesn't work on mw.loadJsonData's read-only tables
	if #rows == 0 then
		return ''
	end
	return wikitable({ 'Stat', 'Value' }, rows)
end

function p.abilities(frame)
	local item, name = getItem(frame)
	if not item then
		return missing(name)
	end
	local rows, gap = {}, ''
	for _, a in ipairs(item.abilities) do
		local cooldown = a.cooldown and (tostring(a.cooldown) .. 's')
		local kind = a.kind:sub(1, 1):upper() .. a.kind:sub(2)
		table.insert(rows, { a['key'], a.name, kind, dash(a.damage), dash(cooldown), dash(a.description) })
		-- damage/cooldown don't apply to every ability, but every ability should be described
		if not a.description then
			gap = MISSING_CAT
		end
	end
	if #rows == 0 then
		return ''
	end
	return wikitable({ 'Key', 'Ability', 'Type', 'Damage', 'Cooldown', 'Description' }, rows) .. gap
end

return p