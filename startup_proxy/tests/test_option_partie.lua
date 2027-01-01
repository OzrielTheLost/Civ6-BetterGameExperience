-- Test hors jeu de src/option_partie.lua : les lignes des options « No First/Last moves (BGE) »,
-- « Disable Advanced UI indicators (BGE) », signaux d'équipe, « Fair Wonders & Great People (BGE) »,
-- « Minimum War Duration (BGE) » (avec ses choix, table DomainValues, et les presets de MPH, table
-- ConfigurationUpdates) et délégations des coéquipiers ajoutées à la table Parameters avant chaque lecture des options de partie.
--   lua startup_proxy/tests/test_option_partie.lua
local function ReadFile(path)
	local f = assert(io.open(path, "rb"));
	local s = f:read("a");
	f:close();
	return s;
end

local dir = (arg and arg[0] or ""):match("^(.*)[/\\]") or ".";
local BLOC = ReadFile(dir .. "/../../textes/bgd_textes.lua") .. ReadFile(dir .. "/../../textes/bgd_texte.lua") .. ReadFile(dir .. "/../src/option_partie.lua");

local failures = 0;
local function Check(name, ok)
	print((ok and "ok      " or "ECHEC   ") .. name);
	if not ok then failures = failures + 1; end
end

-- Choix de « Minimum War Duration (BGE) » : table DomainValues simulée, commune aux bases ci-dessous.
-- Rend nil pour une requête qui ne la concerne pas.
local DOMAINE = "BgdDureeGuerre";
local function RequeteChoix(choix, sql, ...)
	local args = { ... };
	if args[1] ~= DOMAINE then return nil; end
	if sql:find("^SELECT Value FROM DomainValues WHERE Domain = %?1") then
		local r = {};
		for i, c in ipairs(choix) do r[i] = c; end
		return r;
	end
	-- La valeur est un littéral entier du SQL, jamais un paramètre ni un texte entre apostrophes.
	local valeur, ordre = sql:match("^INSERT INTO DomainValues %(Domain, Value, Name, SortIndex%) VALUES %(%?1, (%d+), %?2, (%d+)%)$");
	assert(valeur, "requête inattendue sur DomainValues : " .. sql);
	table.insert(choix, { Value = math.tointeger(tonumber(valeur)), Name = args[2], SortIndex = tonumber(ordre) });
	return {};
end
local function ChoixComplets()
	local t = {};
	for i, v in ipairs({ 0, 5, 10, 15, 19, 23, 30 }) do t[i] = { Value = v }; end
	return t;
end

-- Base simulée : SELECT et INSERT sur Parameters, choix de DomainValues, ou écriture refusée. Pas de
-- presets (testés plus bas).
local function NewScreen(lang, refuse, rows, actif, choix)
	local rows, journal, discovered = rows or {}, {}, 0;
	choix = choix or {};
	local DB = {
		ConfigurationQuery = function(sql, ...)
			local args = { ... };
			if args[1] == DOMAINE then
				if refuse and sql:find("^INSERT") then error("attempt to write a readonly database"); end
				return RequeteChoix(choix, sql, ...);
			end
			if sql:find("ConfigurationUpdates", 1, true) then return {}; end
			if sql:find("^INSERT") then
				assert(sql:find("^INSERT INTO Parameters "), "écriture inattendue : " .. sql);
				if refuse then error("attempt to write a readonly database"); end
				table.insert(rows, { ParameterId = args[1], Name = args[2], Description = args[3], SortIndex = args[4], sql = sql,
					Domain = sql:match("%?3, '(%w+)'"), DefaultValue = tonumber(sql:match("%?3, '%w+', (%d+),")),
					ChangeableAfterGameStart = tonumber(sql:match("'GameOptions', 0, 0, 0, (%d)")) });
				return {};
			end
			if sql:find("^UPDATE") then
				if refuse then error("attempt to write a readonly database"); end
				for _, row in ipairs(rows) do
					if row.ParameterId == args[1] then
						local key, value = sql:match("SET (%w+) = (%d+)");
						row[key] = tonumber(value);
					end
				end
				return {};
			end
			local r = {};
			for _, row in ipairs(rows) do
				if row.ParameterId == args[1] then
					-- Retail DB exposes this BOOLEAN column as a Lua boolean.
					if sql:find("SELECT ChangeableAfterGameStart", 1, true) then
						table.insert(r, {ChangeableAfterGameStart=row.ChangeableAfterGameStart == 1});
					else table.insert(r, row); end
				end
			end
			return r;
		end,
	};
	local SetupParameters = {};
	function SetupParameters:Data_DiscoverParameters() discovered = discovered + 1; return "liste"; end
	-- Règle du jeu simulée : le paramètre dit lui-même s'il est modifiable (client : false).
	function SetupParameters:Parameter_GetEnabled(p) return p.base ~= false; end
	function SetupParameters:Parameter_FilterValues(p, values) return values; end
	-- Règle du jeu simulée pour un paramètre à liste (`p.lecture` : valeur de la configuration) :
	-- hors liste, l'hôte prend et écrit le défaut, un client (`p.base` faux) est en erreur.
	function SetupParameters:Parameter_SyncConfigurationValues(p)
		for _, v in ipairs(p.Values) do if v.Value == p.lecture then p.Value = v; return false; end end
		if p.base == false then p.Error = { Id = "MissingDomainValue" }; return false; end
		for _, v in ipairs(p.Values) do if v.Value == 0 then p.Value = v; end end
		return true;
	end
	local env = {
		-- Pas de rawget, rawset ni setfenv : HavokScript ne les a pas.
		pcall = pcall, print = function() end, tostring = tostring, tonumber = tonumber, type = type, string = string, ipairs = ipairs,
		DB = DB, SetupParameters = SetupParameters, QueryCache = { vieux = true },
		Locale = { GetCurrentLanguage = function() return { Type = lang }; end },
		Civ6Proxy_Journal = function(t) table.insert(journal, t); end,
		Civ6Proxy_Actif = actif ~= nil and function() return actif.valeur; end or nil,
	};
	assert(load(BLOC, "@option_partie.lua", "t", env))();
	env.Recharger = function()
		-- Nouvelle inclusion de SetupParameters.lua : la table est recréée, puis le bloc est relu.
		local S = {};
		function S:Data_DiscoverParameters() discovered = discovered + 1; return "liste"; end
		function S:Parameter_GetEnabled(p) return p.base ~= false; end
		env.SetupParameters = S;
		assert(load(BLOC, "@option_partie.lua", "t", env))();
	end;
	return env, rows, journal, function() return discovered; end, choix;
end

do
	local env, rows, journal, discovered = NewScreen("fr_FR");
	local r = env.SetupParameters.Data_DiscoverParameters({});
	Check("lecture d'origine appelée, résultat rendu", r == "liste" and discovered() == 1);
	Check("six lignes ajoutées, dans l'ordre", #rows == 6 and rows[1].ParameterId == "BGD_DEPART_SIMULTANE"
		and rows[2].ParameterId == "BGD_INDICATEURS_OFF");
	Check("libellé « No First/Last moves (BGE) », aide en français", rows[1].Name == "No First/Last moves (BGE)"
		and rows[1].Description:find("^Tous les joueurs commencent et finissent") ~= nil);
	Check("team pings: localized, disabled by default, network game option", rows[3].ParameterId == "BGD_TEAM_PINGS"
        and rows[3].SortIndex == 45 and rows[3].Name == "Signaux d’équipe (BGE)" and rows[3].DefaultValue == 0
        and rows[3].ChangeableAfterGameStart == 0);
	Check("merveilles et personnages : libellé, aide en français, sous les signaux (46)", rows[4].ParameterId == "BGD_PRIORITES_TOUR"
		and rows[4].Name == "Fair Wonders & Great People (BGE)" and rows[4].SortIndex == 46
		and rows[4].Description:find("^Quand plusieurs joueurs finissent la même merveille mondiale") ~= nil);
	Check("merveilles et personnages : réseau seulement, booléenne, décochée par défaut, figée au lancement",
		rows[4].sql:find("'bool', 0, 'Game', %?1, 'GameOptions', 0, 0, 0, 0, %?4") ~= nil and rows[4].DefaultValue == 0
		and rows[4].ChangeableAfterGameStart == 0);
	Check("délégations des coéquipiers : libellé et aide en français, décochée par défaut, en dernier (48)",
		rows[6].ParameterId == "BGD_DELEGATIONS_EQUIPE" and rows[6].SortIndex == 48 and rows[6].DefaultValue == 0
		and rows[6].ChangeableAfterGameStart == 1 and rows[6].Name == "Accepter les délégations des coéquipiers (BGE)"
		and rows[6].Description:find("^Dans les parties en équipes, une délégation") ~= nil);
    Check("position 43 dans les options", rows[1].SortIndex == 43);
	Check("réseau seulement, option de partie booléenne, cochée par défaut",
		rows[1].sql:find("'bool', 1, 'Game', %?1, 'GameOptions', 0, 0, 0, 1, %?4") ~= nil and rows[1].DefaultValue == 1);
	Check("cache des requêtes vidé", next(env.QueryCache) == nil);
	Check("libellé « Disable Advanced UI indicators (BGE) », aide en français, juste en dessous (44)",
		rows[2].Name == "Disable Advanced UI indicators (BGE)" and rows[2].SortIndex == 44
		and rows[2].Description:find("^Masque pour tous les joueurs les indicateurs avancés") ~= nil);
	Check("indicateurs : réseau seulement, booléenne, décochée par défaut",
		rows[2].sql:find("'bool', 0, 'Game', %?1, 'GameOptions', 0, 0, 0, 1, %?4") ~= nil and rows[2].DefaultValue == 0);
	Check("journal", #journal == 6 and journal[1] == "option : BGD_DEPART_SIMULTANE ajoutée à Parameters"
		and journal[2] == "option : BGD_INDICATEURS_OFF ajoutée à Parameters");
	env.SetupParameters.Data_DiscoverParameters({});
	Check("pas de doublon à la lecture suivante", #rows == 6 and discovered() == 2);
end

-- « Minimum War Duration (BGE) » : un menu, valeurs entières.
do
	local env, rows, journal, _, choix = NewScreen("fr_FR");
	env.SetupParameters.Data_DiscoverParameters({});
	local g = rows[5];
	Check("durée de guerre : libellé, aide en français, sous les merveilles (47)", g.ParameterId == "BGD_DUREE_GUERRE"
		and g.Name == "Minimum War Duration (BGE)" and g.SortIndex == 47 and g.Description:find("^Durée minimale d'une guerre") ~= nil);
	Check("durée de guerre : réseau seulement, son domaine, 0 par défaut, figée au lancement", g.Domain == DOMAINE
		and g.sql:find("'BgdDureeGuerre', 0, 'Game', %?1, 'GameOptions', 0, 0, 0, 0, %?4") ~= nil);
	local lus = {};
	for i, c in ipairs(choix) do lus[i] = c.Value .. "=" .. c.Name; end
	Check("durée de guerre : choix dans l'ordre, valeur du jeu et tours en ligne", table.concat(lus, "|") ==
		"0=Par défaut (valeur du jeu ou du mod)|5=5 tours (vitesse en ligne)|10=8 tours (vitesse en ligne)|15=10 tours (vitesse en ligne)"
		.. "|19=12 tours (vitesse en ligne)|23=15 tours (vitesse en ligne)|30=20 tours (vitesse en ligne)");
	-- Conversion du jeu : GameSpeed_Durations de ONLINE_HALF, sinon 66 %, tronqué.
	local exact, bon = { [5] = 5, [10] = 8, [15] = 10, [30] = 20 }, true;
	for _, c in ipairs(choix) do
		if c.Value ~= 0 then bon = bon and c.Name:match("^%d+") == tostring(exact[c.Value] or c.Value * 66 // 100); end
	end
	Check("durée de guerre : tours affichés selon la conversion du jeu", bon);
	Check("durée de guerre : journal", journal[5] == "option : BGD_DUREE_GUERRE ajoutée à Parameters");
	env.QueryCache = { garde = true };
	env.SetupParameters.Data_DiscoverParameters({});
	Check("durée de guerre : choix ajoutés une fois, cache gardé ensuite", #choix == 7 and env.QueryCache.garde);
	-- Une valeur perdue est remise, seule.
	table.remove(choix, 3);
	env.SetupParameters.Data_DiscoverParameters({});
	Check("durée de guerre : seul le choix manquant est remis", #choix == 7 and choix[7].Value == 10 and choix[7].SortIndex == 3);
	-- Ligne avec un autre défaut : le message parle d'une valeur, pas d'une case.
	g.DefaultValue = 10;
	env.SetupParameters.Data_DiscoverParameters({});
	Check("durée de guerre : défaut remis, message juste", g.DefaultValue == 0
		and journal[#journal] == "option : BGD_DUREE_GUERRE : valeur par défaut 0");
end

do
	-- Choix refusés : l'option manque, les autres sont là, journalisé une fois.
	local env, rows, journal = NewScreen("fr_FR");
	local requete = env.DB.ConfigurationQuery;
	env.DB.ConfigurationQuery = function(sql, ...)
		if sql:find("^INSERT INTO DomainValues") then error("readonly"); end
		return requete(sql, ...);
	end;
	env.SetupParameters.Data_DiscoverParameters({});
	env.SetupParameters.Data_DiscoverParameters({});
	Check("durée de guerre : choix refusés, option absente, les autres présentes", #rows == 5);
	local n = 0;
	for _, t in ipairs(journal) do if t:find("choix refusés", 1, true) then n = n + 1; end end
	Check("durée de guerre : refus journalisé une fois", n == 1);
end

do
	-- Machine qui ne peut pas écrire : clé absente (sauvegarde ou hôte sans l'option), valeur inconnue.
	local env = NewScreen("fr_FR");
	local S, G = env.SetupParameters, "BGD_DUREE_GUERRE";
	local function Lire(id, lecture, base)
		local p = { ParameterId = id, Values = ChoixComplets(), lecture = lecture, base = base };
		return S:Parameter_SyncConfigurationValues(p), p;
	end
	for _, v in ipairs({ "absente", 7 }) do
		local lecture = v;
		if v == "absente" then lecture = nil; end
		local ecrire, p = Lire(G, lecture, false);
		Check("client, valeur " .. tostring(v) .. " : défaut affiché, sans erreur ni écriture", ecrire == false and p.Error == nil and p.Value.Value == 0);
	end
	local ecrire, p = Lire(G, 10, false);
	Check("client, valeur 10 : affichée", ecrire == false and p.Value.Value == 10);
	ecrire, p = Lire(G, nil, true);
	Check("hôte, clé absente : le jeu écrit le défaut, comme avant", ecrire == true and p.Value.Value == 0);
	ecrire, p = Lire("AUTRE", nil, false);
	Check("paramètre du jeu en erreur : laissé tel quel", p.Error ~= nil and p.Value == nil);
end

do
	local env, rows = NewScreen("en_US");
	env.SetupParameters.Data_DiscoverParameters({});
	Check("même libellé, aide en anglais", rows[1].Name == "No First/Last moves (BGE)" and rows[1].Description:find("^Every player starts and ends") ~= nil);
	Check("indicateurs : aide en anglais", rows[2].Description:find("^Hides BetterGameExperience's advanced indicators") ~= nil);
end

do
	-- Ligne d'une version précédente, décochée par défaut, restée dans la base.
	local env, rows, journal = NewScreen("fr_FR", false, { { ParameterId = "BGD_DEPART_SIMULTANE", DefaultValue = 0 },
		{ ParameterId = "BGD_INDICATEURS_OFF", DefaultValue = 1 }, { ParameterId = "BGD_TEAM_PINGS", DefaultValue = 1 },
		{ ParameterId = "BGD_PRIORITES_TOUR", DefaultValue = 1 },
		{ ParameterId = "BGD_DUREE_GUERRE", DefaultValue = 0 },
		{ ParameterId = "BGD_DELEGATIONS_EQUIPE", DefaultValue = 0, ChangeableAfterGameStart = 1 } }, nil, ChoixComplets());
	env.SetupParameters.Data_DiscoverParameters({});
	Check("ancienne ligne : cochée par défaut, sans doublon", #rows == 6 and rows[1].DefaultValue == 1);
	Check("ancienne ligne des indicateurs : décochée par défaut", rows[2].DefaultValue == 0);
	Check("ancienne ligne des signaux d'équipe (pré-0.10.0, cochée) : décochée par défaut", rows[3].DefaultValue == 0);
	Check("ancienne ligne des merveilles et personnages : décochée par défaut", rows[4].DefaultValue == 0);
	Check("ancienne ligne : cache vidé, journal", next(env.QueryCache) == nil
		and #journal == 4 and journal[1] == "option : BGD_DEPART_SIMULTANE : cochée par défaut"
		and journal[2] == "option : BGD_INDICATEURS_OFF : décochée par défaut"
		and journal[3] == "option : BGD_TEAM_PINGS : décochée par défaut");
	env.SetupParameters.Data_DiscoverParameters({});
	Check("ancienne ligne : une seule mise à jour", #journal == 4);
end

do
	local env, rows, journal, discovered = NewScreen("fr_FR", true);
	local r = env.SetupParameters.Data_DiscoverParameters({});
	Check("écriture refusée : l'écran se construit quand même", r == "liste" and discovered() == 1 and #rows == 0);
	Check("écriture refusée : journalisée une fois", #journal == 1 and journal[1]:find("erreur") ~= nil);
	env.SetupParameters.Data_DiscoverParameters({});
	Check("pas de répétition au journal", #journal == 1);
end

do
	-- Options grisées chez un hôte dont BetterGameExperience est désactivé.
	local actif = { valeur = 0 };
	local env, _, journal = NewScreen("fr_FR", false, nil, actif);
	local S = env.SetupParameters;
	Check("BGE désactivé : les six options grisées",
		not S:Parameter_GetEnabled({ ParameterId = "BGD_DEPART_SIMULTANE" })
		and not S:Parameter_GetEnabled({ ParameterId = "BGD_INDICATEURS_OFF" })
		and not S:Parameter_GetEnabled({ ParameterId = "BGD_TEAM_PINGS" })
		and not S:Parameter_GetEnabled({ ParameterId = "BGD_PRIORITES_TOUR" })
		and not S:Parameter_GetEnabled({ ParameterId = "BGD_DUREE_GUERRE" })
		and not S:Parameter_GetEnabled({ ParameterId = "BGD_DELEGATIONS_EQUIPE" }));
	Check("BGE désactivé : les options du jeu restent modifiables", S:Parameter_GetEnabled({ ParameterId = "GameSpeeds" }) == true);
	Check("BGE désactivé : journalisé une fois", #journal == 1 and journal[1]:find("grisées") ~= nil);
	actif.valeur = 1;
	Check("BGE réactivé : options modifiables", S:Parameter_GetEnabled({ ParameterId = "BGD_TEAM_PINGS" }) == true
		and #journal == 2 and journal[2]:find("modifiables") ~= nil);
	Check("client : règle du jeu gardée", S:Parameter_GetEnabled({ ParameterId = "BGD_TEAM_PINGS", base = false }) == false);
	env.Recharger();
	actif.valeur = 0;
	Check("SetupParameters.lua inclus une deuxième fois : nouvelle table enveloppée aussi",
		env.SetupParameters:Parameter_GetEnabled({ ParameterId = "BGD_TEAM_PINGS" }) == false);
	local S = env.SetupParameters;
	assert(load(BLOC, "@option_partie.lua", "t", env))();
	Check("bloc relu sur la même table : une seule enveloppe", env.SetupParameters == S
		and S:Parameter_GetEnabled({ ParameterId = "BGD_TEAM_PINGS" }) == false);
	actif.valeur = nil;
	local env2 = NewScreen("fr_FR");
	Check("sans la native (ancien proxy) : options modifiables",
		env2.SetupParameters:Parameter_GetEnabled({ ParameterId = "BGD_DEPART_SIMULTANE" }) == true);
end

do
	-- Existing rows with the old flag are migrated even when the default is already correct.
	local env, rows = NewScreen("en_US", false, {
		{ ParameterId="BGD_DEPART_SIMULTANE", DefaultValue=1, ChangeableAfterGameStart=1 },
		{ ParameterId="BGD_INDICATEURS_OFF", DefaultValue=0, ChangeableAfterGameStart=1 },
		{ ParameterId="BGD_TEAM_PINGS", DefaultValue=0, ChangeableAfterGameStart=1 },
	}, nil, ChoixComplets());
	env.SetupParameters:Data_DiscoverParameters();
	Check("existing ping row locked after start; other settings unchanged", rows[3].ChangeableAfterGameStart == 0
		and rows[1].ChangeableAfterGameStart == 1 and rows[2].ChangeableAfterGameStart == 1);
	Check("old database metadata invalidates query cache", next(env.QueryCache) == nil);
	env.QueryCache = {unchanged=true};
	env.SetupParameters:Data_DiscoverParameters();
	Check("retail boolean columns do not trigger repeated writes/cache invalidation", env.QueryCache.unchanged);
end

do
	local env = NewScreen("en_US", false, nil, {valeur=1});
	local S = env.SetupParameters;
	local values = {};
	local pol, session, gameState = 0, true, 0;
	local peers = {
		[0]={announcement="current@lobby#host", status=1, human=true},
		[1]={announcement="current@lobby#peer", status=1, human=true},
		[2]={status=3, human=false}, -- Native observer, without BGE.
	};
	env.Network = {IsInSession=function() return session; end, GetGameHostPlayerID=function() return 0; end,
		IsPlayerConnected=function(id) return not peers[id].offline; end};
	env.GameStateTypes = {GAMESTATE_PREGAME=0};
	env.SlotStatus = {SS_TAKEN=1, SS_OBSERVER=3};
	env.GameConfiguration = {GetValue=function(k) return values[k]; end,
		GetGameState=function() return gameState; end, GetMultiplayerPlayerIDs=function() return {0,1,2}; end};
	env.Civ6Proxy_PolActifs = function() return pol; end;
	env.Civ6Proxy_Version = function() return "current"; end;
	env.PlayerConfigurations = {};
	for id, peer in pairs(peers) do
		env.PlayerConfigurations[id] = {GetValue=function() return peer.announcement; end,
			IsHuman=function() return peer.human; end, GetSlotStatus=function() return peer.status; end};
	end
	local function Enabled(id, base) return S:Parameter_GetEnabled({ParameterId=id, base=base}); end
	local ping, depart, ui = "BGD_TEAM_PINGS", "BGD_DEPART_SIMULTANE", "BGD_INDICATEURS_OFF";
	Check("pending/mixed POL cannot enable pings or simultaneous turns", not Enabled(ping) and not Enabled(depart));
	Check("advanced UI restriction, teammates' delegations and stock settings do not require POL", Enabled(ui)
		and Enabled("BGD_DELEGATIONS_EQUIPE") and Enabled("GameSpeeds"));
	values[ping], values[depart] = true, 1;
	local prio = "BGD_PRIORITES_TOUR";
	Check("sans POL, merveilles et personnages ne se cochent pas", not Enabled(prio));
	values[prio] = true;
	Check("sans POL, un choix resté coché peut être décoché", Enabled(prio));
	values[prio] = nil;
	Check("saved on choices can be disabled in mixed lobbies", Enabled(ping) and Enabled(depart));
	values[ping], values[depart] = false, false;
	Check("mixed lobby cannot re-enable a disabled choice", not Enabled(ping) and not Enabled(depart));
	-- Durée de guerre, sans POL : le menu reste ouvert tant que la valeur n'est pas celle par défaut,
	-- et n'offre alors que cette valeur et le retour au défaut.
	local guerre = "BGD_DUREE_GUERRE";
	local tous = ChoixComplets();
	local function Offerts(valeur, id)
		values[guerre] = valeur;
		local t = {};
		for i, c in ipairs(S:Parameter_FilterValues({ ParameterId = id or guerre }, tous)) do t[i] = c.Value; end
		return table.concat(t, " ");
	end
	for _, v in ipairs({ "absente", 0, false }) do
		if v == "absente" then values[guerre] = nil; else values[guerre] = v; end
		Check("sans POL, durée de guerre " .. tostring(v) .. " : pas modifiable", not Enabled(guerre));
	end
	values[guerre] = 10;
	Check("sans POL, durée de guerre à 10 : modifiable, pas pour un client", Enabled(guerre) and not Enabled(guerre, false));
	Check("sans POL, durée de guerre à 10 : seuls 10 et le défaut sont offerts", Offerts(10) == "0 10" and Offerts(10.0) == "0 10");
	Check("la liste reçue n'est pas modifiée", #tous == 7);
	Check("sans POL, valeur inconnue : liste entière, le jeu remet le défaut", Offerts(7) == "0 5 10 15 19 23 30");
	Check("sans POL, les autres listes du jeu ne sont pas filtrées", Offerts(10, "GameSpeeds") == "0 5 10 15 19 23 30");
	local lecturePol = env.Civ6Proxy_PolActifs;
	env.Civ6Proxy_PolActifs = function() error("unavailable"); end;
	Check("verdict illisible : liste réduite, comme sans POL", Offerts(10) == "0 10");
	env.Civ6Proxy_PolActifs = lecturePol;
	pol = 1;
	values[guerre] = nil;
	Check("avec POL, durée de guerre modifiable par l'hôte, tous les choix offerts", Enabled(guerre)
		and not Enabled(guerre, false) and Offerts(10) == "0 5 10 15 19 23 30");
	Check("pings require observers before being selected; other POL does not", not Enabled(ping) and Enabled(depart));
	Check("avec POL, l'hôte peut cocher merveilles et personnages, sans condition sur les observateurs ; pas un client",
		Enabled(prio) and not Enabled(prio, false));
	for _, bad in ipairs({"old@lobby#observer", "current@old#observer", "current@lobby#"}) do
		peers[2].announcement = bad;
		Check("incompatible/stale observer blocks pings: "..bad, not Enabled(ping));
	end
	peers[2].announcement = "current@lobby#observer";
	Check("compatible lobby can enable both POL settings", Enabled(ping) and Enabled(depart));
	peers[1].announcement = nil;
	Check("new incompatible human blocked before cached POL updates", not Enabled(ping) and not Enabled(depart));
	peers[1].offline = true;
	Check("disconnected seats ignored", Enabled(ping) and Enabled(depart));
	Check("client/stock restrictions preserved", not Enabled(ping, false) and not Enabled(ui, false));
	for _, state in ipairs({1,2}) do
		gameState = state; -- Running game and loaded-save lobby, regardless of cached DB metadata.
		for _, value in ipairs({false,true}) do
			values[ping] = value;
			Check("pings locked after start for either saved value", not Enabled(ping));
			values[prio] = value;
			Check("merveilles et personnages non modifiable après le lancement, cochée ou non", not Enabled(prio));
		end
		for _, value in ipairs({0, 10, 19}) do
			values[guerre] = value;
			Check("durée de guerre " .. value .. " non modifiable après le lancement", not Enabled(guerre));
		end
		Check("UI restriction and simultaneous-turn option retain live behavior", Enabled(ui) and Enabled(depart));
	end
	gameState, session, pol = 0, false, 0;
	Check("before session creation host can prepare choices", Enabled(ping) and Enabled(depart));
	session = true;
	values[ping] = false;
	env.Civ6Proxy_PolActifs = nil;
	Check("missing POL native fails closed", not Enabled(ping) and not Enabled(depart) and Enabled(ui));
	env.Civ6Proxy_PolActifs = function() error("unavailable"); end;
	Check("failed POL native leaves normal controls intact", not Enabled(ping) and Enabled(ui));
end

-- Annonce restée sur un emplacement après un swap (rapport BGE-141E15) : son identité n'est pas
-- celle de l'occupant, ou, sans identité, son jeton personnel est aussi sur un autre emplacement.
do
	local env = NewScreen("en_US", false, nil, {valeur=1});
	local S = env.SetupParameters;
	local values = {};
	local seats = {
		[0]={BGD_VERSION="current@lobby#h~100", NETWORK_NAME="Host@100"},
		[1]={BGD_VERSION="current@lobby#m~111", NETWORK_NAME="Mateo@111"},
		[2]={BGD_VERSION="current@lobby#m~111", NETWORK_NAME="StulioS@222"},
	};
	env.Network = {IsInSession=function() return true; end, GetGameHostPlayerID=function() return 0; end,
		IsPlayerConnected=function() return true; end};
	env.GameStateTypes = {GAMESTATE_PREGAME=0};
	env.SlotStatus = {SS_TAKEN=1, SS_OBSERVER=3};
	env.GameConfiguration = {GetValue=function(k) return values[k]; end,
		GetGameState=function() return 0; end, GetMultiplayerPlayerIDs=function() return {0,1,2}; end};
	env.Civ6Proxy_PolActifs = function() return 1; end;
	env.Civ6Proxy_Version = function() return "current"; end;
	env.PlayerConfigurations = {};
	for id, seat in pairs(seats) do
		env.PlayerConfigurations[id] = {GetValue=function(_, k) return seat[k]; end,
			IsHuman=function() return true; end, GetSlotStatus=function() return 1; end};
	end
	local depart = "BGD_DEPART_SIMULTANE";
	values[depart] = false;
	Check("inherited announcement (other identity) blocks POL settings", not S:Parameter_GetEnabled({ParameterId=depart}));
	seats[2].BGD_VERSION = "current@lobby#s~222";
	Check("own announcements on every seat allow POL settings", S:Parameter_GetEnabled({ParameterId=depart}));
	for _, seat in pairs(seats) do seat.NETWORK_NAME = nil; seat.BGD_VERSION = seat.BGD_VERSION:gsub("~%d+$", ""); end
	seats[2].BGD_VERSION = seats[1].BGD_VERSION;
	Check("without identities, a personal token on two seats blocks POL settings", not S:Parameter_GetEnabled({ParameterId=depart}));
end

-- Bans de MPH : LEADER_NONE ajoutée aux valeurs de BansQuery, une fois par état de la base.
local function NewBans(sqlBans, ligneNone, refuse)
	local etat, requetes, dv, journal = 100, 0, {}, {};
	local DB = {
		ConfigurationChanges = function() return etat; end,
		ConfigurationQuery = function(sql, ...)
			requetes = requetes + 1;
			if sql:find("MphPreset", 1, true) then return {}; end
			if (...) == DOMAINE then return ChoixComplets(); end
			if sql:find("INSERT INTO DomainValues", 1, true) then
				if refuse then error("attempt to write a readonly database"); end
				table.insert(dv, { Domain = sql:match("VALUES %('(%w+)'"), Value = sql:match("VALUES %('%w+', '([%w_]+)'"),
					Name = sql:match("'(LOC_[%w_]+)'"), SortIndex = tonumber(sql:match("(%d+)%)$")) });
				etat = etat + 1;
				return {};
			end
			if sql:find("FROM Queries", 1, true) then
				return sqlBans and { { SQL = sqlBans } } or {};
			end
			if sql:find("FROM DomainValues", 1, true) then
				local r = {};
				for _, v in ipairs(dv) do
					if v.Domain == "BansQuery" and v.Value == "LEADER_NONE" then r[#r + 1] = v; end
				end
				return r;
			end
			if sql:find("FROM Players", 1, true) then
				return ligneNone and { { LeaderType = "LEADER_NONE" } } or {};
			end
			-- Presets de MPH : absents ici (test à part plus bas).
			if sql:find("ConfigurationUpdates", 1, true) then return {}; end
			-- Options BGE : déjà là.
			if sql:find("^SELECT") then return { { ParameterId = (...), DefaultValue = 1, ChangeableAfterGameStart = 1 } }; end
			return {};
		end,
	};
	local S = {};
	function S:Data_DiscoverParameters() return "liste"; end
	local env = {
		pcall = pcall, print = function() end, tostring = tostring, tonumber = tonumber, type = type, string = string, ipairs = ipairs,
		DB = DB, SetupParameters = S, QueryCache = { vieux = true },
		Locale = { GetCurrentLanguage = function() return { Type = "fr_FR" }; end },
		Civ6Proxy_Journal = function(t) table.insert(journal, t); end,
	};
	assert(load(BLOC, "@option_partie.lua", "t", env))();
	return env, dv, journal, function() return requetes; end, function() etat = etat + 1; end;
end

local SQL_MPH = "SELECT 'BansQuery' AS Domain, LeaderType AS Value FROM Players WHERE (Domain='Players:Expansion2_Players') OR Domain='PLAYER_NONE' ";
do
	local env, dv, journal, requetes, changer = NewBans(SQL_MPH);
	env.SetupParameters.Data_DiscoverParameters({});
	Check("bans : LEADER_NONE ajoutée, en tête, nom de MPH", #dv == 1 and dv[1].Domain == "BansQuery" and dv[1].Value == "LEADER_NONE"
		and dv[1].Name == "LOC_LEADER_NONE_NAME" and dv[1].SortIndex == 0);
	Check("bans : cache vidé, journal", next(env.QueryCache) == nil and journal[#journal] == "option : bans : LEADER_NONE ajoutée aux valeurs de BansQuery");
	local n = requetes();
	env.SetupParameters.Data_DiscoverParameters({});
	env.SetupParameters.Data_DiscoverParameters({});
	local apres = requetes() - n;
	env.SetupParameters.Data_DiscoverParameters({});
	Check("bans : pas revérifiée tant que la base ne change pas", #dv == 1 and requetes() - n == apres * 3 / 2);
	changer();
	env.SetupParameters.Data_DiscoverParameters({});
	Check("bans : base changée, valeur présente : pas de doublon", #dv == 1);
end

do
	local env, dv = NewBans(nil);
	env.SetupParameters.Data_DiscoverParameters({});
	Check("bans : sans MPH, rien", #dv == 0);
	env, dv = NewBans("SELECT 'BansQuery' AS Domain FROM Players WHERE Domain='Players:Expansion2_Players'");
	env.SetupParameters.Data_DiscoverParameters({});
	Check("bans : requête sans PLAYER_NONE (autre version de MPH), rien", #dv == 0);
	env, dv = NewBans(SQL_MPH, true);
	env.SetupParameters.Data_DiscoverParameters({});
	Check("bans : ligne PLAYER_NONE fournie par un mod, rien", #dv == 0);
	local journal;
	env, dv, journal = NewBans(SQL_MPH, false, true);
	Check("bans : écriture refusée, lecture rendue quand même", env.SetupParameters.Data_DiscoverParameters({}) == "liste"
		and #dv == 0 and journal[#journal] == "option : bans : écriture refusée, LEADER_NONE absente de BansQuery");
end

-- Presets PPL de MPH (8 duel, 9 équipe) : lignes de ConfigurationUpdates corrigées ou ajoutées.
local function NewPresets(avecMph, avecBbm, avecSailor, langue, bloc)
	local etat, journal = 100, {};
	local nomDuel = avecMph and "MPH_PRESET_PPL_DUEL_NAME" or nil;
	-- Lignes simulées : { preset, groupe, id, valeur }.
	local lignes = {};
	if avecMph then
		for _, p in ipairs({ "8", "9" }) do
			table.insert(lignes, { p, "Map", "MAP_SIZE", "MAPSIZE_DUEL" });
			table.insert(lignes, { p, "Map", "sea_level", p == "8" and "1" or "2" });
			if avecBbm then table.insert(lignes, { p, "Map", "BBSRidge", "0" }); end
		end
		-- Les autres presets n'ont pas tous une ligne MAP_SIZE.
		for p = 1, 10 do
			if p < 8 or p == 10 then table.insert(lignes, { tostring(p), "Game", "CITY_STATE_COUNT", "9" }); end
		end
	end
	local GUERRE = "BGD_DUREE_GUERRE";
	-- Lignes de Parameters déjà en place, avec une autre valeur par défaut ; LEADER_NONE pas encore dans les bans.
	local params, banAucun, ecritures = {}, false, 0;
	local function Trouver(p, g, id)
		for _, l in ipairs(lignes) do
			if l[1] == p and (g == nil or l[2] == g) and l[3] == id then return l; end
		end
	end
	local DB = {
		ConfigurationChanges = function() return etat; end,
		ConfigurationQuery = function(sql, p, g, id)
			-- Comme le jeu : toute écriture change l'état de la base, même si la valeur est la même.
			if not sql:find("^%s*SELECT") then etat = etat + 1; ecritures = ecritures + 1; end
			if p == DOMAINE then return ChoixComplets(); end
			if sql:find("FROM Queries", 1, true) then return { { SQL = "... Domain = 'PLAYER_NONE'" } }; end
			if sql:find("'LEADER_NONE'", 1, true) then
				if sql:find("^INSERT") then banAucun = true; end
				return (banAucun and sql:find("FROM DomainValues", 1, true)) and { { Value = "LEADER_NONE" } } or {};
			end
			if sql:find("^UPDATE Parameters") then
				local colonne, v = sql:match("SET (%w+) = (%d+) WHERE");
				params[p][colonne] = tonumber(v);
				return {};
			end
			if sql:find("'" .. GUERRE .. "'", 1, true) then
				if sql:find("^SELECT TargetValue") then
					local l = Trouver(p, "Game", GUERRE);
					return l and { { TargetValue = l[4] } } or {};
				end
				if sql:find("^UPDATE ConfigurationUpdates") then
					Trouver(p, "Game", GUERRE)[4] = math.tointeger(tonumber(sql:match("SET TargetValue = (%d+) WHERE")));
					return {};
				end
				assert(sql:find("^INSERT INTO ConfigurationUpdates"), sql);
				table.insert(lignes, { p, "Game", GUERRE, math.tointeger(tonumber(sql:match("'" .. GUERRE .. "', (%d+), 0, 0 FROM"))) });
				return {};
			end
			-- Une ligne quelconque du preset.
			if sql:find("^SELECT TargetId FROM ConfigurationUpdates") and not sql:find("TargetId = ", 1, true) then
				for _, l in ipairs(lignes) do if l[1] == p then return { { TargetId = l[3] } }; end end
				return {};
			end
			if sql:find("SELECT Name FROM DomainValues", 1, true) then return nomDuel == "MPH_PRESET_PPL_DUEL_NAME" and { {} } or {}; end
			if sql:find("^UPDATE DomainValues") then nomDuel = sql:match("SET Name = '([^']+)'"); return {}; end
			if sql:find("FROM Maps", 1, true) then return avecBbm and { { File = "pangaea_ultima.lua" } } or {}; end
			if sql:find("ConfigurationId = 'BBSRidge'", 1, true) then return avecBbm and { { ParameterId = "BBS_RIDGES" } } or {}; end
			if sql:find("SAILORGC_", 1, true) and sql:find("FROM Parameters", 1, true) then
				return avecSailor and { { ParameterId = "x" } } or {};
			end
			if sql:find("^SELECT TargetId FROM ConfigurationUpdates") then
				if sql:find("TargetValue = 'MAPSIZE_DUEL'", 1, true) then
					local l = Trouver(p, nil, "MAP_SIZE");
					return (l and l[4] == "MAPSIZE_DUEL") and { {} } or {};
				end
				if sql:find("TargetId = 'MAP_SIZE'", 1, true) then return Trouver(p, nil, "MAP_SIZE") and { {} } or {}; end
				local l = Trouver(p, g, id);
				-- La ligne a-t-elle déjà la valeur voulue ?
				local voulue = sql:match("TargetValue IS NOT '?([%w_%.]+)'? OR Hash <> 0");
				return l and l[4] ~= voulue and { {} } or {};
			end
			if sql:find("^UPDATE ConfigurationUpdates SET TargetValue = 'MAPSIZE_SMALL'") then
				Trouver(p, nil, "MAP_SIZE")[4] = "MAPSIZE_SMALL";
				return {};
			end
			if sql:find("^UPDATE ConfigurationUpdates") then
				Trouver(p, g, id)[4] = sql:match("SET TargetValue = '?([%w_%.]+)'?,");
				return {};
			end
			if sql:find("^INSERT INTO ConfigurationUpdates") then
				assert(Trouver(p, nil, "MAP_SIZE"), "ajout sans ligne de MPH");
				table.insert(lignes, { p, g, id, sql:match("%?3, '?([%w_%.]+)'?, 0, 0") });
				return {};
			end
			if sql:find("^SELECT") then
				params[p] = params[p] or { ParameterId = p, DefaultValue = 1, ChangeableAfterGameStart = 1 };
				return { params[p] };
			end
			return {};
		end,
	};
	local S = {};
	function S:Data_DiscoverParameters() return "liste"; end
	local env = {
		pcall = pcall, print = function() end, tostring = tostring, tonumber = tonumber, type = type, string = string, ipairs = ipairs,
		table = table, DB = DB, SetupParameters = S, QueryCache = { vieux = true },
		Locale = { GetCurrentLanguage = function() return { Type = langue or "fr_FR" }; end },
		Civ6Proxy_Journal = function(t) table.insert(journal, t); end,
	};
	assert(load(bloc or BLOC, "@option_partie.lua", "t", env))();
	env.NomDuel = function() return nomDuel; end;
	env.Ecritures = function() return ecritures; end;
	return env, function(p, g, id) local l = Trouver(p, g, id); return l and l[4]; end, journal, lignes;
end

do
	local env, valeur, journal, lignes = NewPresets(true, true, true);
	env.SetupParameters.Data_DiscoverParameters({});
	Check("presets : PPL Team en Small, PPL Duel reste en Duel", valeur("9", "Map", "MAP_SIZE") == "MAPSIZE_SMALL" and valeur("8", "Map", "MAP_SIZE") == "MAPSIZE_DUEL");
	Check("presets : niveau de la mer bas pour les deux", valeur("8", "Map", "sea_level") == "1" and valeur("9", "Map", "sea_level") == "1");
	Check("presets : Pangée Ultime pour les deux", valeur("8", "Map", "MAP_SCRIPT") == "pangaea_ultima.lua" and valeur("9", "Map", "MAP_SCRIPT") == "pangaea_ultima.lua");
	Check("presets : ridges classiques pour les deux", valeur("8", "Map", "BBSRidge") == "1" and valeur("9", "Map", "BBSRidge") == "1");
	local sailor = true;
	for _, p in ipairs({ "8", "9" }) do
		sailor = sailor and valeur(p, "Game", "SAILORGC_FREQUENCY") == "175" and valeur(p, "Game", "SAILORGC_EXPERIENCE") == "0"
			and valeur(p, "Game", "SAILORGC_TECH") == "0" and valeur(p, "Game", "SAILORGC_HEAL") == "0";
	end
	Check("presets : Goody Huts 175 %, sans expérience, technologie ni soins", sailor);
	Check("presets : nom français Duel PPL", env.NomDuel() == "Duel PPL");
	Check("presets : journal", (journal[#journal] or ""):find("presets PPL de MPH corrigés", 1, true) ~= nil);
	local function Presets()
		local k = 0;
		for _, t in ipairs(journal) do if t:find("presets PPL", 1, true) then k = k + 1; end end
		return k;
	end
	local n = #lignes;
	env.SetupParameters.Data_DiscoverParameters({});
	Check("presets : pas refait tant que la base ne change pas", #lignes == n and Presets() == 1);
end

do
	local env, valeur, _, lignes = NewPresets(true, false, false);
	env.SetupParameters.Data_DiscoverParameters({});
	Check("presets : sans BBM ni Goody Huts, carte et huttes laissées", valeur("9", "Map", "MAP_SCRIPT") == nil
		and valeur("9", "Map", "BBSRidge") == nil and valeur("9", "Game", "SAILORGC_FREQUENCY") == nil and valeur("9", "Map", "MAP_SIZE") == "MAPSIZE_SMALL" and #lignes == 12 + 10);
	env, valeur, _, lignes = NewPresets(false, true, true);
	env.SetupParameters.Data_DiscoverParameters({});
	Check("presets : sans MPH, rien", #lignes == 0);
	env = NewPresets(true, false, false, "en_US");
	env.SetupParameters.Data_DiscoverParameters({});
	Check("presets : en anglais, nom de MPH gardé", env.NomDuel() == "MPH_PRESET_PPL_DUEL_NAME");
end

-- Durée de guerre des presets de MPH : une ligne par preset, y compris à 0, jamais pour « aucun ».
do
	local GUERRE = "BGD_DUREE_GUERRE";
	-- La table du bloc, telle que livrée puis avec d'autres nombres.
	local function Bloc(nombres)
		local b = BLOC;
		for p, v in pairs(nombres) do
			local n;
			b, n = b:gsub("(\n\t\t%[" .. p .. "%] = )%d+,", "%1" .. v .. ",");
			assert(n == 1, "ligne du preset " .. p .. " introuvable");
		end
		return b;
	end
	local env, valeur, journal, lignes = NewPresets(true, false, false);
	env.SetupParameters.Data_DiscoverParameters({});
	local function Compte()
		local n, zeros = 0, true;
		for _, l in ipairs(lignes) do if l[3] == GUERRE then n = n + 1; zeros = zeros and l[4] == 0; end end
		return n, zeros;
	end
	local n, zeros = Compte();
	Check("presets de guerre : dix lignes, toutes à 0 pour l'instant, y compris sans ligne MAP_SIZE", n == 10 and zeros);
	Check("presets de guerre : pas de ligne pour « aucun »", valeur("0", "Game", GUERRE) == nil);
	Check("presets de guerre : journal", table.concat(journal, "\n"):find("option : durée de guerre : 10 preset(s) de MPH réglé(s)", 1, true) ~= nil);
	env.QueryCache = { garde = true };
	env.DB.ConfigurationChanges = nil; -- Sans le compteur, tout est revérifié à chaque lecture.
	local nj = #journal;
	env.SetupParameters.Data_DiscoverParameters({});
	local refait = false;
	for i = nj + 1, #journal do refait = refait or journal[i]:find("durée de guerre", 1, true) ~= nil; end
	Check("presets de guerre : revérifiés sans rien réécrire", Compte() == 10 and not refait);

	-- Un nombre changé dans la table suffit, aussi sur une base qui a déjà les lignes.
	env, valeur, journal, lignes = NewPresets(true, false, false, nil, Bloc({ [4] = 10, [9] = 23 }));
	table.insert(lignes, { "4", "Game", GUERRE, 0 });
	env.SetupParameters.Data_DiscoverParameters({});
	Check("presets de guerre : 4 à 10 (ligne mise à jour), 9 à 23, les autres à 0", valeur("4", "Game", GUERRE) == 10
		and valeur("9", "Game", GUERRE) == 23 and valeur("1", "Game", GUERRE) == 0 and valeur("10", "Game", GUERRE) == 0);
	Check("presets de guerre : pas de doublon", (Compte()) == 10);

	-- Passage d'un preset à 8 tours à un preset par défaut, puis choix manuel (Config_Write du jeu).
	local config = {};
	local function Ecrire(id, v)
		config[id] = v;
		for _, l in ipairs(lignes) do
			if id == "MPH_PRESET" and l[1] == tostring(v) then config[l[3]] = l[4]; end
		end
	end
	Ecrire("MPH_PRESET", 4);
	Check("preset 4 : 10 (8 tours)", config[GUERRE] == 10);
	Ecrire("MPH_PRESET", 1);
	Check("preset 4 puis preset 1 : retour à 0", config[GUERRE] == 0);
	Ecrire(GUERRE, 15);
	Check("choix manuel après le preset : gardé", config[GUERRE] == 15);
	Ecrire("MPH_PRESET", 0);
	Check("preset « aucun » : le choix en place reste", config[GUERRE] == 15);

	-- Valeur hors du menu : refusée, journalisée une fois.
	env, valeur, journal, lignes = NewPresets(true, false, false, nil, Bloc({ [2] = 12 }));
	env.SetupParameters.Data_DiscoverParameters({});
	env.SetupParameters.Data_DiscoverParameters({});
	local refus = 0;
	for _, t in ipairs(journal) do if t:find("preset 2 : durée de guerre 12 inconnue", 1, true) then refus = refus + 1; end end
	Check("presets de guerre : valeur hors du menu comptée pour 0", valeur("2", "Game", GUERRE) == 0 and refus == 1);
end

-- À la deuxième lecture des options, rien n'est réécrit et le cache des requêtes est gardé, dans
-- n'importe quel ordre des trois vérifications (bans, durée de guerre, presets PPL).
do
	local B, G, P = "AjouterBans", "AjouterPresetsGuerre", "CorrigerPresetsPPL";
	for _, ordre in ipairs({ { B, G, P }, { B, P, G }, { G, B, P }, { G, P, B }, { P, B, G }, { P, G, B } }) do
		local i, vus = 0, {};
		local bloc, n = BLOC:gsub("pcall%((%w+)%);", function(f)
			if f ~= B and f ~= G and f ~= P then return nil; end
			i = i + 1; vus[f] = true;
			return "pcall(" .. ordre[i] .. ");";
		end);
		assert(i == 3 and vus[B] and vus[G] and vus[P], "appels introuvables dans Ajouter");
		local env, _, journal = NewPresets(true, true, true, nil, bloc);
		env.SetupParameters.Data_DiscoverParameters({});
		local quoi = " (" .. table.concat(ordre, ", ") .. ")";
		Check("première lecture : écritures, cache vidé" .. quoi, env.Ecritures() > 20 and next(env.QueryCache) == nil);
		for lecture = 2, 4 do
			env.QueryCache = { garde = true };
			local e, j = env.Ecritures(), #journal;
			env.SetupParameters.Data_DiscoverParameters({});
			Check("lecture " .. lecture .. " : aucune écriture, cache gardé, pas de journal" .. quoi,
				env.Ecritures() == e and env.QueryCache.garde == true and #journal == j);
		end
	end
end

-- L'état retenu est celui d'après les écritures : la dernière vérification (presets PPL) ne relit plus rien dès
-- la deuxième lecture, les autres dès la troisième.
do
	local env = NewPresets(true, true, true);
	env.SetupParameters.Data_DiscoverParameters({});
	local base, lues, ppl = env.DB.ConfigurationQuery, 0, 0;
	env.DB.ConfigurationQuery = function(sql, ...)
		if sql:find("ConfigurationUpdates", 1, true) then lues = lues + 1; end
		if sql:find("'MAP_SIZE'", 1, true) then ppl = ppl + 1; end
		return base(sql, ...);
	end;
	env.SetupParameters.Data_DiscoverParameters({});
	Check("deuxième lecture : presets PPL pas relus", ppl == 0);
	lues = 0;
	env.SetupParameters.Data_DiscoverParameters({});
	Check("base inchangée : presets pas relus", lues == 0);
	env.DB.ConfigurationQuery("UPDATE Autre SET x = 1");
	env.SetupParameters.Data_DiscoverParameters({});
	Check("base changée par un autre : presets relus", lues > 0);
end

-- Le cache est vidé APRÈS l'écriture des presets de guerre, sans compter sur les autres : seule une de leurs
-- lignes a changé, et une requête faite pendant l'écriture remet quelque chose dans le cache.
do
	local env, valeur, _, lignes = NewPresets(true, true, true);
	env.SetupParameters.Data_DiscoverParameters({});
	env.SetupParameters.Data_DiscoverParameters({});
	for i, l in ipairs(lignes) do
		if l[1] == "3" and l[3] == "BGD_DUREE_GUERRE" then table.remove(lignes, i); break; end
	end
	env.DB.ConfigurationQuery("UPDATE Autre SET x = 1");
	env.QueryCache = { perime = true };
	local base = env.DB.ConfigurationQuery;
	env.DB.ConfigurationQuery = function(sql, ...)
		if sql:find("^INSERT INTO ConfigurationUpdates") then env.QueryCache = { perime = true }; end
		return base(sql, ...);
	end;
	local e = env.Ecritures();
	env.SetupParameters.Data_DiscoverParameters({});
	Check("presets de guerre : une seule écriture, cache vidé après", env.Ecritures() == e + 1
		and valeur("3", "Game", "BGD_DUREE_GUERRE") == 0 and next(env.QueryCache) == nil);
end

-- Erreur de la base au milieu des écritures : signalée une fois, pas de boucle, cache vidé.
for _, cas in ipairs({
	{ "presets de guerre", "'BGD_DUREE_GUERRE'", "durée de guerre, presets : " },
	{ "presets PPL", "^UPDATE ConfigurationUpdates SET TargetValue = 'MAPSIZE_SMALL'", "presets PPL : " },
}) do
	local env, _, journal = NewPresets(true, true, true);
	local base, vues = env.DB.ConfigurationQuery, 0;
	env.DB.ConfigurationQuery = function(sql, ...)
		if not sql:find("^SELECT") and sql:find(cas[2]) then
			vues = vues + 1;
			if cas[1] == "presets PPL" or vues == 4 then
				env.QueryCache = { perime = true }; -- Des lignes ont déjà été écrites avant l'erreur.
				error("base verrouillée");
			end
			if vues > 4 then error("nouvel essai"); end
		end
		return base(sql, ...);
	end;
	local function Erreurs()
		local n = 0;
		for _, t in ipairs(journal) do if t:find(cas[3], 1, true) then n = n + 1; end end
		return n;
	end
	env.SetupParameters.Data_DiscoverParameters({});
	Check(cas[1] .. " : erreur journalisée, cache vidé", Erreurs() == 1 and next(env.QueryCache) == nil);
	-- La deuxième lecture peut réessayer (une autre vérification a pu écrire après) ; ensuite, plus rien.
	env.SetupParameters.Data_DiscoverParameters({});
	local e, v, n = env.Ecritures(), vues, Erreurs();
	env.QueryCache = { garde = true };
	env.SetupParameters.Data_DiscoverParameters({});
	env.SetupParameters.Data_DiscoverParameters({});
	Check(cas[1] .. " : pas de boucle après une erreur", env.Ecritures() == e and vues == v and Erreurs() == n and env.QueryCache.garde == true);
end

print(failures == 0 and "tout est bon" or (failures .. " échec(s)"));
os.exit(failures == 0 and 0 or 1);
