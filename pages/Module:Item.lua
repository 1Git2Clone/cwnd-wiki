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

-- Tiers in the game's order, as in src/item.rs (the JSON data has no order of its own).
local TIERS = { 'Rainbow', 'Epic', 'Ultimate', 'Sky', 'True', 'Destiny', 'Aureate' }

-- Every item of one type, one subsection and table per tier, e.g. {{Item list|Weapon}} on the Weapons page.
function p.list(frame)
	local itemType = mw.text.trim(frame:getParent().args[1] or '')
	if itemType == '' then
		return '<strong class="error">{{Item list}} needs an item type, e.g. {{Item list|Weapon}}.</strong>'
	end
	local data = mw.loadJsonData('Module:Items/data.json')
	local byTier = {}
	local found = false
	for name, item in pairs(data) do
		if item.type == itemType then
			local tier = item.tier or ''
			byTier[tier] = byTier[tier] or {}
			table.insert(byTier[tier], name)
			found = true
		end
	end
	if not found then
		return "''No " .. itemType .. " items yet.''"
	end
	local out = {}
	local order = mw.clone(TIERS)
	table.insert(order, '') -- items without a tier go last
	for _, tier in ipairs(order) do
		local names = byTier[tier]
		if names then
			table.sort(names)
			local rows = {}
			for _, name in ipairs(names) do
				local item = data[name]
				local image = item.image and ('[[File:' .. item.image .. '|40px|link=' .. name .. ']] ') or ''
				table.insert(rows, { image .. '[[' .. name .. ']]', dash(item.summary) })
			end
			table.insert(out, '=== ' .. (tier == '' and 'No tier' or tier) .. ' ===')
			table.insert(out, wikitable({ 'Item', 'Summary' }, rows))
		end
	end
	return table.concat(out, '\n')
end

return p