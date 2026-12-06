-- Test hors jeu de src/salon.lua, merveilles naturelles et cités-États de l'hôte :
--   lua startup_proxy/tests/test_reglages_salon.lua
-- Chaque machine a sa copie de la configuration de partie et des configurations de joueur, comme
-- dans le jeu : GameConfiguration.SetValue et PlayerConfiguration:SetValue n'écrivent que sur leur
-- machine, BroadcastPlayerInfo recopie la configuration du joueur local chez les autres. Le preset de
-- MPH est simulé en écrivant les listes d'une machine après l'ouverture du salon.
-- - un client qui a d'autres listes que l'hôte prend les siennes, et le lancement part ;
-- - un client pas encore à jour retient le lancement, qui part dès qu'il l'est ;
-- - un client qui ne le devient jamais : lancement arrêté, son nom dans le chat ;
-- - un client sans cette version, ou une réponse d'un autre salon, n'est pas attendu ;
-- - un joueur qui n'est plus prêt pendant l'attente l'annule ;
-- - l'ordre d'une liste ne compte pas ; un hôte sans offre ne change rien chez les clients.

local dir = arg[0]:match("^(.*)[/\\]") or ".";
local function ReadFile(path)
	local f = assert(io.open(path, "rb"));
	local s = f:read("a");
	f:close();
	return s;
end
local BLOCK = ReadFile(dir .. "/../../textes/bgd_textes.lua") .. ReadFile(dir .. "/../../textes/bgd_texte.lua") .. ReadFile(dir .. "/../src/salon.lua");

local failures = 0;
local function check(cond, what)
	if not cond then
		failures = failures + 1;
		print("ÉCHEC : " .. what);
	end
end

local function NewEvent()
	local e = { handlers = {} };
	e.Add = function(h) table.insert(e.handlers, h); end
	e.Remove = function(h)
		for i, x in ipairs(e.handlers) do
			if x == h then table.remove(e.handlers, i); return; end
		end
	end
	e.Fire = function(...) for _, h in ipairs(e.handlers) do h(...); end end
	return e;
end

local function Copie(v)
	if type(v) ~= "table" then return v; end
	local t = {};
	for i, x in ipairs(v) do t[i] = x; end
	return t;
end

local HOTE = {
	EXCLUDE_NATURAL_WONDERS = { "FEATURE_KRAKATOA", "FEATURE_DALLOL", "FEATURE_OUNIANGA" },
	EXCLUDE_CITY_STATES = { "CIVILIZATION_KUMASI" },
	CITY_STATE_COUNT = 9,
};
local PRESET = {
	EXCLUDE_NATURAL_WONDERS = { "FEATURE_KRAKATOA" },
	EXCLUDE_CITY_STATES = { "CIVILIZATION_KUMASI", "CIVILIZATION_VILNIUS" },
	CITY_STATE_COUNT = 12,
};

-- `joueurs` : { { nom, proxy = true|false, valeurs = { clé = valeur } } ... }, l'hôte en premier.
local function NewLobby(joueurs)
	local lobby = { machines = {}, chat = {}, host = 0, tokens = 0, lancements = 0, arrets = 0, pret = {} };
	local n = #joueurs;
	for id = 0, n - 1 do
		local m = { id = id, values = {}, game = {} };
		for k, v in pairs(HOTE) do m.game[k] = Copie(v); end
		for pid = 0, n - 1 do
			m.values[pid] = {};
			for k, v in pairs(joueurs[pid + 1].valeurs or {}) do m.values[pid][k] = v; end
		end
		lobby.machines[id] = m;
	end

	local function Broadcast(from)
		for _, m in pairs(lobby.machines) do
			if m.id ~= from then
				m.values[from] = {};
				for k, v in pairs(lobby.machines[from].values[from]) do m.values[from][k] = v; end
			end
		end
		for _, m in pairs(lobby.machines) do
			if m.events then m.events.PlayerInfoChanged.Fire(from); end
		end
	end

	for id = 0, n - 1 do
		local m = lobby.machines[id];
		local j = joueurs[id + 1];
		local env = setmetatable({}, { __index = _G });
		m.env = env;
		m.events = setmetatable({}, { __index = function(t, k) local e = NewEvent(); rawset(t, k, e); return e; end });
		m.luaEvents = setmetatable({}, { __index = function(t, k) local e = NewEvent(); rawset(t, k, e); return e; end });
		env.Events, env.LuaEvents = m.events, m.luaEvents;
		env.ContextPtr = { IsHidden = function() return false; end };
		env.Locale = { GetCurrentLanguage = function() return { Type = "en_US" }; end, Lookup = function(s) return s; end };
		env.SlotStatus = { SS_TAKEN = 1, SS_OPEN = 2, SS_OBSERVER = 3 };
		env.ChatTargetTypes = { CHATTARGET_ALL = -1, CHATTARGET_PLAYER = -3 };
		local function Ctrl()
			local c = { cache = false };
			function c:SetHide(v) self.cache = v; end
			function c:IsHidden() return self.cache; end
			function c:SetDisabled() end
			function c:SetText() end
			function c:SetToolTipString() end
			function c:RegisterCallback() end
			function c:RegisterEndCallback(f) self.fin = f; end
			function c:SetToBeginning() end
			function c:Play() self.joue = true; end
			return c;
		end
		env.Controls = { BGD_CheckButton = Ctrl(), BGD_SalonMinuteur = Ctrl() };
		env.Mouse = { eLClick = 1, eMouseEnter = 2 };
		env.UI = { PlaySound = function() end };
		env.DB = { ConfigurationChanges = function() return 1; end, ConfigurationQuery = function() return {}; end };
		env.GameConfiguration = {
			GetValue = function(k) return Copie(m.game[k]); end,
			-- `m.bloque` : la valeur écrite ne tient pas (le preset la réécrit aussitôt, par exemple).
			SetValue = function(k, v)
				m.ecritures = (m.ecritures or 0) + 1;
				if not m.bloque then m.game[k] = Copie(v); end
			end,
			IsNetworkMultiplayer = function() return true; end,
			IsHotseat = function() return false; end,
			IsPlayByCloud = function() return false; end,
			GetMultiplayerPlayerIDs = function()
				local ids = {};
				for pid = 0, n - 1 do table.insert(ids, pid); end
				return ids;
			end,
		};
		env.MapConfiguration = { GetValue = function() return nil; end };
		env.PlayerConfigurations = setmetatable({}, { __index = function(_, pid)
			if m.values[pid] == nil then return nil; end
			return {
				GetValue = function(_, k) return m.values[pid][k]; end,
				SetValue = function(_, k, v)
					assert(pid == id, "une machine n'écrit que sa propre configuration");
					m.values[pid][k] = v;
				end,
				IsHuman = function() return true; end,
				GetSlotStatus = function() return 1; end,
				GetPlayerName = function() return joueurs[pid + 1].nom; end,
				GetReady = function() return lobby.pret[pid] == true; end,
			};
		end });
		env.Network = {
			IsGameHost = function() return id == lobby.host; end,
			GetGameHostPlayerID = function() return lobby.host; end,
			GetLocalPlayerID = function() return id; end,
			IsPlayerConnected = function() return true; end,
			BroadcastPlayerInfo = function() Broadcast(id); end,
			BroadcastGameConfig = function() end,
			LaunchGame = function() lobby.lancements = lobby.lancements + 1; end,
			SendChat = function(text, target, to)
				if string.sub(text, 1, 5) ~= ".bgd_" and not text:find("has BetterGameExperience .- enabled") then
					table.insert(lobby.chat, { from = id, text = text });
				end
			end,
		};
		env.StopCountdown = function() lobby.arrets = lobby.arrets + 1; end
		env.StartLaunchCountdown = function() end
		env.SetLocalReady = function(v) lobby.pret[id] = v; end
		if j.proxy ~= false then
			env.Civ6Proxy_Version = function() return "0.16.0"; end
			env.Civ6Proxy_FixerPol = function() end
			env.Civ6Proxy_Jeton = function() lobby.tokens = lobby.tokens + 1; return "j" .. lobby.tokens; end
			env.Civ6Proxy_Journal = function(t) m.log = (m.log or "") .. t .. "\n"; end
			env.Civ6Proxy_VersionInstallee = function() return "0.16.0"; end
			assert(load(BLOCK, "=salon.lua", "t", env))();
		end
	end

	function lobby.open()
		for id = 0, n - 1 do
			local m = lobby.machines[id];
			local ev = (id == lobby.host) and m.luaEvents.HostGame_ShowStagingRoom or m.luaEvents.JoiningRoom_ShowStagingRoom;
			ev.Fire();
		end
	end
	function lobby.tic(k)
		for _ = 1, k or 1 do
			for id = 0, n - 1 do
				local t = lobby.machines[id].env.Controls.BGD_SalonMinuteur;
				if t.joue and t.fin then t.joue = false; t.fin(); end
			end
		end
	end
	-- Le preset de MPH sur la machine `id` : ses listes à la place de celles de l'hôte.
	function lobby.preset(id)
		for k, v in pairs(PRESET) do lobby.machines[id].game[k] = Copie(v); end
	end
	function lobby.tousPrets()
		for id = 0, n - 1 do lobby.pret[id] = true; end
	end
	-- Fin du compte à rebours chez l'hôte : Network.LaunchGame, tel que le bloc l'enveloppe.
	function lobby.lancer()
		lobby.machines[lobby.host].env.Network.LaunchGame();
	end
	function lobby.messages(motif)
		local k = 0;
		for _, c in ipairs(lobby.chat) do
			if c.text:find(motif) then k = k + 1; end
		end
		return k;
	end
	return lobby;
end

local function MemesListes(game)
	local function texte(v) return type(v) == "table" and table.concat(v, ",") or tostring(v); end
	for k, v in pairs(HOTE) do
		if texte(game[k]) ~= texte(v) then return false; end
	end
	return true;
end

local ATTENTE = "Launch on hold: Bob does not have the host's natural wonder and city%-state settings yet%.";

-- Le preset a réécrit les listes de Bob : il reprend celles de l'hôte, le lancement part.
do
	local l = NewLobby({ { nom = "Hote" }, { nom = "Bob" }, { nom = "Alice" } });
	l.open();
	l.preset(1);
	l.tic(2);
	check(MemesListes(l.machines[1].game), "Bob a les listes de l'hôte");
	check((l.machines[1].log or ""):find("the host's values written here: EXCLUDE_NATURAL_WONDERS") ~= nil, "journalisé chez Bob");
	check(l.machines[2].ecritures == nil, "Alice, déjà à jour, n'écrit rien");
	local jeton = tostring(l.machines[0].values[0].BGD_REGLAGES_HOTE):match("^([^|]*)|");
	local reponse = l.machines[0].values[1].BGD_REGLAGES;
	check(jeton ~= nil and type(reponse) == "string" and reponse:sub(1, #jeton + 1) == jeton .. "#",
		"réponse de Bob reçue par l'hôte, avec son jeton : " .. tostring(reponse));
	l.tousPrets();
	l.lancer();
	check(l.lancements == 1, "lancé tout de suite");
	check(#l.chat == 0, "rien dans le chat");
end

-- Bob pas encore à jour au lancement : retenu, puis lancé dès qu'il l'est.
do
	local l = NewLobby({ { nom = "Hote" }, { nom = "Bob" }, { nom = "Alice" } });
	l.open();
	l.tic(1);
	l.machines[1].bloque = true;
	l.preset(1);
	l.tic(1);
	l.tousPrets();
	l.lancer();
	check(l.lancements == 0, "retenu");
	check(l.messages(ATTENTE) == 1, "dit une fois dans le chat");
	l.lancer();
	check(l.lancements == 0 and l.messages(ATTENTE) == 1, "second appel : toujours retenu, pas redit");
	l.tic(2);
	check(l.lancements == 0, "toujours retenu");
	l.machines[1].bloque = false;
	l.tic(3);
	check(l.lancements == 1, "lancé quand Bob a les listes de l'hôte (" .. l.lancements .. ")");
	check(l.arrets >= 1, "compte à rebours arrêté avant");
	check((l.machines[0].log or ""):find("every player has the host's values, launch") ~= nil, "journalisé chez l'hôte");
	l.tic(3);
	check(l.lancements == 1, "une seule fois");
end

-- Bob ne le devient jamais : lancement arrêté, son nom dans le chat, rien de lancé.
do
	local l = NewLobby({ { nom = "Hote" }, { nom = "Bob" } });
	l.open();
	l.tic(1);
	l.machines[1].bloque = true;
	l.preset(1);
	l.tic(1);
	l.tousPrets();
	l.lancer();
	l.tic(25);
	check(l.lancements == 0, "pas lancé");
	check(l.messages("Bob's game settings differ from the host's%. Bob, please leave the lobby and join it again") == 1, "Bob nommé une fois");
	check((l.machines[0].log or ""):find("launch stopped, still different at Bob") ~= nil, "journalisé chez l'hôte");
	l.machines[1].bloque = false;
	l.tic(3);
	check(l.lancements == 0, "pas relancé sans nouveau compte à rebours");
	l.lancer();
	check(l.lancements == 1, "lancé au compte à rebours suivant");
end

-- Bob sans BetterGameExperience, avec une réponse restée d'une sauvegarde : pas attendu.
do
	local l = NewLobby({ { nom = "Hote" }, { nom = "Bob", proxy = false, valeurs = { BGD_REGLAGES = "j0#p0:1-2-3-4" } } });
	l.open();
	l.preset(1);
	l.tic(2);
	check(l.machines[1].ecritures == nil, "rien d'écrit chez Bob sans le bloc");
	l.tousPrets();
	l.lancer();
	check(l.lancements == 1, "pas attendu");
end

-- Un joueur qui n'est plus prêt pendant l'attente l'annule.
do
	local l = NewLobby({ { nom = "Hote" }, { nom = "Bob" }, { nom = "Alice" } });
	l.open();
	l.tic(1);
	l.machines[1].bloque = true;
	l.preset(1);
	l.tic(1);
	l.tousPrets();
	l.lancer();
	l.pret[2] = false;
	l.tic(1);
	check((l.machines[0].log or ""):find("held launch dropped") ~= nil, "attente annulée");
	l.machines[1].bloque = false;
	l.tic(3);
	check(l.lancements == 0, "pas lancé");
end

-- Même liste dans un autre ordre : rien d'écrit.
do
	local l = NewLobby({ { nom = "Hote" }, { nom = "Bob" } });
	l.open();
	l.machines[1].game.EXCLUDE_NATURAL_WONDERS = { "FEATURE_OUNIANGA", "FEATURE_KRAKATOA", "FEATURE_DALLOL" };
	l.tic(2);
	check(l.machines[1].ecritures == nil, "autre ordre : rien d'écrit");
	l.tousPrets();
	l.lancer();
	check(l.lancements == 1, "lancé");
end

-- Hôte sans BetterGameExperience : pas d'offre, Bob garde ses listes.
do
	local l = NewLobby({ { nom = "Hote", proxy = false }, { nom = "Bob" } });
	l.open();
	l.preset(1);
	l.tic(2);
	check(l.machines[1].ecritures == nil, "rien d'écrit sans offre de l'hôte");
end

-- Valeurs absentes chez l'hôte : liste vide chez Bob, nombre laissé tel quel.
do
	local l = NewLobby({ { nom = "Hote" }, { nom = "Bob" } });
	l.machines[0].game.EXCLUDE_CITY_STATES = nil;
	l.machines[0].game.CITY_STATE_COUNT = nil;
	l.open();
	l.machines[1].game.EXCLUDE_CITY_STATES = {};
	l.tic(2);
	check(l.machines[1].ecritures == nil, "liste absente = liste vide, nombre absent ignoré");
	l.preset(1);
	l.tic(2);
	local cs = l.machines[1].game.EXCLUDE_CITY_STATES;
	check(type(cs) == "table" and #cs == 0, "liste vidée chez Bob");
	check(l.machines[1].game.CITY_STATE_COUNT == 12, "nombre laissé tel quel");
	l.tousPrets();
	l.lancer();
	check(l.lancements == 1, "nombre absent chez l'hôte : pas attendu pour lui");
end

if failures == 0 then
	print("réglages salon : tous les tests passent");
else
	print(failures .. " échec(s)");
	os.exit(1);
end
