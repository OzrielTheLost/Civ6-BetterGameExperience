-- Test hors jeu de src/salon.lua :
--   lua startup_proxy/tests/test_salon.lua
-- Plusieurs machines dans un même salon, chacune avec sa copie des configurations de joueur, comme
-- dans le jeu : SetValue n'écrit que sur sa machine, BroadcastPlayerInfo recopie la configuration du
-- joueur local chez les autres et y lève PlayerInfoChanged. Une machine « sans proxy » ne charge
-- pas le bloc. On vérifie les annonces, le verdict de l'hôte et le message du chat au lancement.

local dir = arg[0]:match("^(.*)[/\\]") or ".";
local function ReadFile(path)
	local f = assert(io.open(path, "rb"));
	local s = f:read("a");
	f:close();
	return s;
end
local BLOCK = ReadFile(dir .. "/../../textes/bgd_textes.lua") .. ReadFile(dir .. "/../../textes/bgd_texte.lua") .. ReadFile(dir .. "/../src/salon.lua");
-- Relais de l'hôte en cours de partie (InGame.lua) et écran de chargement (LoadScreen.lua).
local PARTIE = ReadFile(dir .. "/../../textes/bgd_textes.lua") .. ReadFile(dir .. "/../../textes/bgd_texte.lua") .. ReadFile(dir .. "/../src/partie.lua");
local CHARGEMENT = ReadFile(dir .. "/../src/chargement.lua");

local failures = 0;
local function check(cond, what)
	if not cond then
		failures = failures + 1;
		print("ÉCHEC : " .. what);
	end
end

-- a ET b bit à bit, comme le proxy (le Lua du jeu n'a pas d'opérateur bit à bit).
local function EtBits(a, b)
	local r, poids = 0, 1;
	while a > 0 and b > 0 do
		if a % 2 == 1 and b % 2 == 1 then r = r + poids; end
		a, b, poids = a // 2, b // 2, poids * 2;
	end
	return r;
end

local function NewEvent()
	local e = { handlers = {} };
	e.Add = function(h) table.insert(e.handlers, h); end
	e.Fire = function(...) for _, h in ipairs(e.handlers) do h(...); end end
	return e;
end

-- `joueurs` : { { nom, proxy = true|false, version = "x" } ... }, l'hôte en premier (id 0).
-- `options.lang`, `options.hotseat`, `options.valeurs` (valeurs déjà présentes, par joueur, comme
-- après le chargement d'une sauvegarde).
local function NewLobby(joueurs, options)
	options = options or {};
	-- `chat` : les messages visibles, hors annonces d'arrivée (`annonces`) et messages cachés
	-- « .bgd_ » (`caches`) ; `tout` : tous, dans l'ordre.
	local lobby = { machines = {}, chat = {}, annonces = {}, caches = {}, tout = {}, host = 0, tokens = 0 };

	for id = 0, #joueurs - 1 do
		local m = { id = id, values = {}, events = {}, luaEvents = {} };
		for pid = 0, #joueurs - 1 do
			m.values[pid] = {};
			for k, v in pairs((options.valeurs or {})[pid] or {}) do m.values[pid][k] = v; end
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
			m.events.PlayerInfoChanged.Fire(from);
		end
	end

	for id, m in pairs(lobby.machines) do
		local j = joueurs[id + 1];
		local env = setmetatable({}, { __index = _G });
		m.env = env;
		m.events = setmetatable({}, { __index = function(t, k) local e = NewEvent(); rawset(t, k, e); return e; end });
		m.luaEvents = setmetatable({}, { __index = function(t, k) local e = NewEvent(); rawset(t, k, e); return e; end });
		env.Events = m.events;
		env.LuaEvents = m.luaEvents;
		-- Le salon est caché une fois la partie lancée (`m.cache`).
		env.ContextPtr = { IsHidden = function() return m.cache == true; end };
		env.Locale = {
			GetCurrentLanguage = function() return { Type = options.lang or "fr_FR" }; end,
			Lookup = function(s) return s; end,
		};
		env.SlotStatus = { SS_TAKEN = 1, SS_OPEN = 2, SS_OBSERVER = 3 };
		env.ChatTargetTypes = { CHATTARGET_ALL = -1, CHATTARGET_PLAYER = -3 };
		-- `options.controles` : le XML du salon a le bouton et le minuteur (Controls), comme en jeu.
		if options.controles then
			local function Ctrl()
				local c = { cache = false, inactif = false, callbacks = {} };
				function c:SetHide(v) self.cache = v; end
				function c:IsHidden() return self.cache; end
				function c:SetDisabled(v) self.inactif = v; end
				function c:SetText(t) self.texte = t; end
				function c:SetToolTipString(t) self.aide = t; end
				function c:RegisterCallback(ev, f) self.callbacks[ev] = f; end
				function c:RegisterEndCallback(f) self.fin = f; end
				function c:SetToBeginning() end
				function c:Play() self.joue = true; end
				return c;
			end
			env.Controls = { BGD_CheckButton = Ctrl(), BGD_SalonMinuteur = Ctrl() };
			if options.reset then env.Controls.ResetButton = Ctrl(); env.Controls.ResetButton.cache = options.reset == "cache"; end
			env.Mouse = { eLClick = 1, eMouseEnter = 2 };
			env.UI = { PlaySound = function() end };
		end
		env.GameConfiguration = {
			GetValue = function(key)
				if key == "BGD_TEAM_PINGS" then return options.pings; end
				if key == "BGD_PRIORITES_TOUR" then return options.priorites; end
				if key == "BGD_DUREE_GUERRE" then return options.guerre; end
			end,
			IsNetworkMultiplayer = function() return not options.hotseat; end,
			IsHotseat = function() return options.hotseat == true; end,
			IsPlayByCloud = function() return false; end,
			GetMultiplayerPlayerIDs = function()
				local ids = {};
				for pid = 0, #joueurs - 1 do table.insert(ids, pid); end
				return ids;
			end,
		};
		env.PlayerConfigurations = setmetatable({}, { __index = function(_, pid)
			if m.values[pid] == nil then return nil; end
			return {
				-- As the game does: an empty string reads back as nil.
				GetValue = function(_, k)
					local v = m.values[pid][k];
					if v == "" then return nil; end
					return v;
				end,
				SetValue = function(_, k, v)
					assert(pid == id, "une machine n'écrit que sa propre configuration");
					m.values[pid][k] = v;
				end,
				IsHuman = function() return joueurs[pid + 1].ia ~= true; end,
				GetSlotStatus = function() return joueurs[pid + 1].observer and 3 or 1; end,
				GetPlayerName = function() return joueurs[pid + 1].nom; end,
				GetReady = function() return joueurs[pid + 1].pret == true; end,
			};
		end });
		env.Network = {
			IsGameHost = function() return id == lobby.host; end,
			GetGameHostPlayerID = function() return lobby.host; end,
			GetLocalPlayerID = function() return id; end,
			IsPlayerConnected = function(pid) return joueurs[pid + 1].absent ~= true; end,
			BroadcastPlayerInfo = function()
				m.envois = (m.envois or 0) + 1;
				assert(m.envois < 500, "publication en boucle");
				Broadcast(id);
			end,
			SendChat = function(text, target, to)
				local c = { from = id, to = to, text = text, target = target };
				table.insert(lobby.tout, c);
				if string.sub(text, 1, 5) == ".bgd_" then
					table.insert(lobby.caches, c);
				elseif text:find("has BetterGameExperience .- enabled%.%[ENDCOLOR%]$") then
					table.insert(lobby.annonces, c);
				else
					table.insert(lobby.chat, c);
				end
				-- Remis à tous (CHATTARGET_ALL) ou au seul destinataire (privé), l'expéditeur compris.
				if lobby.coupe then return; end
				for _, d in pairs(lobby.machines) do
					if target ~= -3 or d.id == to or d.id == id then
						if d.env.Events then d.events.MultiplayerChat.Fire(id, to, text, target); end
					end
				end
			end,
		};
		env.StartLaunchCountdown = function() m.countdowns = (m.countdowns or 0) + 1; end
		if j.proxy ~= false then
			-- `indispo` : le proxy de démarrage est là, mais cette machine n'appliquerait pas les
			-- correctifs POL (proxy de GameCore absent ou désactivé).
			env.Civ6Proxy_Version = function()
				if j.indispo then return nil, j.indispo; end
				return j.version or "0.1.0";
			end
			env.Civ6Proxy_FixerPol = function(actif) m.pol = (actif == 1); end
			env.Civ6Proxy_PrioritesTour = function(actif) m.priorites = actif; end
			env.Civ6Proxy_DureeGuerre = function(valeur) m.guerre = valeur; end
			env.Civ6Proxy_PolActifs = function() return m.pol and 1 or 0; end;
			-- `niveau`: drop protection level (1 by default); false: a version without it.
			if j.niveau ~= false then
				env.Civ6Proxy_NiveauDeparts = function() return j.niveau or 1; end
				env.Civ6Proxy_FixerDeparts = function(actif) m.departs = (actif == 1); end
				env.Civ6Proxy_DepartsActifs = function() return m.departs and 1 or 0; end
			end
			-- `synchro`: sync level (1 by default), "off": not installed; false: a version without it.
			if j.synchro ~= false then
				env.Civ6Proxy_NiveauSynchro = function()
					if j.synchro == "off" then return nil; end
					return j.synchro or 1;
				end
				env.Civ6Proxy_FixerSynchro = function(joueur) m.synchro = joueur; end
			end
			-- `compacte`: compact sync protocol (1 by default), 0: hooks not in; false: a version without it.
			if j.compacte ~= false then
				env.Civ6Proxy_SynchroCompacteProtocole = function() return j.compacte or 1; end
			end
			-- `bits`: the POL bits of the player's port (version.rs POL_BITS), 31 by default (Windows);
			-- false for a Mac, which has none of these fixes and none of their natives.
			local portage = (j.bits == nil) and 31 or j.bits;
			if portage ~= false then
				m.portage = portage;
				env.Civ6Proxy_PolBits = function() return portage; end
				env.Civ6Proxy_FixerPolBits = function(b) m.polBits = EtBits(math.tointeger(b) or 0, portage); end
				env.Civ6Proxy_PolBitsActifs = function() return m.pol and (m.polBits or 0) or 0; end
			end
			env.Civ6Proxy_Jeton = function() lobby.tokens = lobby.tokens + 1; return "j" .. lobby.tokens; end
			env.Civ6Proxy_Journal = function(t) m.log = (m.log or "") .. t .. "\n"; end
			env.Civ6Proxy_VersionInstallee = function() return j.version or "0.1.0"; end
			-- `options.avant` : globales et contrôles du StagingRoom.lua de MPH, posés avant le bloc.
			if options.avant then options.avant(env); end
			local chunk = assert(load(BLOCK, "=salon.lua", "t", env));
			chunk();
		end
	end

	-- Ouverture du salon : l'hôte d'abord, puis ceux qui le rejoignent.
	function lobby.open()
		for id = 0, #joueurs - 1 do
			local m = lobby.machines[id];
			local ev = (id == lobby.host) and m.luaEvents.HostGame_ShowStagingRoom or m.luaEvents.JoiningRoom_ShowStagingRoom;
			ev.Fire();
		end
	end
	-- `n` tics du minuteur sur chaque machine où il tourne.
	function lobby.tic(n)
		for _ = 1, n or 1 do
			for _, m in pairs(lobby.machines) do
				local t = m.env.Controls and m.env.Controls.BGD_SalonMinuteur;
				if t and t.joue and t.fin then t.joue = false; t.fin(); end
			end
		end
	end
	function lobby.bouton(id)
		return lobby.machines[id].env.Controls.BGD_CheckButton;
	end
	function lobby.countdown()
		for _, m in pairs(lobby.machines) do m.env.StartLaunchCountdown(); end
	end
	function lobby.verdict()
		return lobby.machines[lobby.host].values[lobby.host].BGD_VERDICT;
	end
	-- Le drapeau du verdict, "1" ou "0" (nil sans verdict).
	function lobby.actif()
		local v = lobby.verdict();
		return v and v:match("^[^:]*:([01]):");
	end
	return lobby;
end

-- Conclusion de chaque machine équipée au lancement : l'état passé au proxy (Civ6Proxy_FixerPol),
-- qui doit concorder avec la ligne du journal.
local function Pol(lobby, id)
	local m = lobby.machines[id];
	local last;
	for v in (m.log or ""):gmatch("lancement : correctifs POL (%S+)") do last = v; end
	local etat = (m.pol == true) and "actifs" or "désactivés";
	if last ~= nil and last ~= etat then
		return "journal " .. last .. " / état " .. etat;
	end
	return etat;
end

local function LastChat(lobby)
	local c = lobby.chat[#lobby.chat];
	return c and c.text or "";
end

-- 1. Tous équipés : verdict 1, message vert, une seule fois.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Zoé" } });
	l.open();
	check(l.actif() == "1", "tous équipés : verdict 1 (" .. tostring(l.verdict()) .. ")");
	l.countdown();
	check(#l.chat == 1 and l.chat[1].from == 0, "un seul message, de l'hôte");
	check(LastChat(l):find("^%[COLOR_GREEN%]BGE %- ") and LastChat(l):find("POL fixes enabled", 1, true), "message vert : " .. LastChat(l));
	l.countdown();
	check(#l.chat == 1, "pas de second message identique");
	check(l.machines[1].countdowns == 2, "le compte à rebours d'origine est toujours lancé");
	for id = 0, 2 do check(Pol(l, id) == "actifs", "machine " .. id .. " : POL actifs (" .. tostring(Pol(l, id)) .. ")"); end
end

-- 2. Un joueur sans proxy : verdict 0, message rouge qui le nomme.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob", proxy = false }, { nom = "Zoé" } });
	l.open();
	check(l.actif() == "0", "sans proxy : verdict 0");
	l.countdown();
	local t = LastChat(l);
	check(t:find("^%[COLOR_RED%]BGE %- Without BetterGameExperience: Bob%."), "message rouge : " .. t);
	check(t:find("POL fixes disabled for this game.", 1, true), "correctifs POL désactivés : " .. t);
	check(not t:find("Zoé", 1, true), "Zoé est équipée");
	check(#l.chat == 1, "Zoé, vue par l'hôte, n'écrit rien");
	check(Pol(l, 0) == "désactivés" and Pol(l, 2) == "désactivés", "POL désactivés chez l'hôte et Zoé");
end

-- 3. Valeur restée d'une sauvegarde chez un joueur qui n'a plus le proxy : ancien jeton, ne compte pas.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob", proxy = false } },
		{ valeurs = { [1] = { BGD_VERSION = "0.1.0@ancien#vieux" } } });
	l.open();
	check(l.actif() == "0", "valeur d'une sauvegarde : verdict 0");
	l.countdown();
	check(LastChat(l):find("Without BetterGameExperience: Bob", 1, true), "Bob compté sans proxy : " .. LastChat(l));
end

-- 4. Autre version, en anglais.
do
	local l = NewLobby({ { nom = "Host" }, { nom = "Bob", version = "0.0.9" } }, { lang = "en_US" });
	l.open();
	check(l.actif() == "0", "autre version : verdict 0");
	l.countdown();
	local t = LastChat(l);
	check(t:find("BetterGameExperience version other than 0.1.0: Bob (0.0.9).", 1, true), "version citée : " .. t);
	check(t:find("POL fixes disabled for this game.", 1, true), "anglais : " .. t);
end

-- 5. IA et joueurs déconnectés ne comptent pas ; un client n'envoie rien au lancement.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "IA", proxy = false, ia = true }, { nom = "Parti", proxy = false, absent = true } });
	l.open();
	check(l.actif() == "1", "IA et absent ignorés : verdict 1");
	l.countdown();
	check(#l.chat == 1, "seul l'hôte écrit");
end

-- 6. Hôte sans proxy : aucun verdict ; le premier client équipé le dit. Bob (id 1) n'a pas le
-- proxy : c'est Zoé (id 2) qui écrit, une fois.
do
	local l = NewLobby({ { nom = "Hôte", proxy = false }, { nom = "Bob", proxy = false }, { nom = "Zoé" }, { nom = "Léo" } });
	l.open();
	check(l.verdict() == nil, "hôte sans proxy : pas de verdict");
	l.countdown();
	local deZoe = 0;
	for _, c in ipairs(l.chat) do
		check(c.from ~= 0 and c.text:find("^%[COLOR_RED%]BGE %- The host does not have BetterGameExperience"), "message d'un client : " .. c.text);
		if c.from == 2 then deZoe = deZoe + 1; end
	end
	check(deZoe == 1, "Zoé écrit une fois");
	check(Pol(l, 2) == "désactivés" and Pol(l, 3) == "désactivés", "POL désactivés chez les clients");
end

-- 10. Verdict périmé sorti d'une sauvegarde : l'hôte avait le proxy, il ne l'a plus. Il rediffuse
-- sa configuration, verdict « 1 » compris : les clients ne doivent pas y croire.
do
	local l = NewLobby({ { nom = "Hôte", proxy = false }, { nom = "Bob" }, { nom = "Zoé" } },
		{ valeurs = {
			[0] = { BGD_VERSION = "0.1.0@j1#j1", BGD_VERDICT = "0.1.0@j1:1:b1,z1" },
			[1] = { BGD_VERSION = "0.1.0@j1#b1" },
			[2] = { BGD_VERSION = "0.1.0@j1#z1" },
		} });
	l.open();
	for _, m in pairs(l.machines) do m.events.PlayerInfoChanged.Fire(0); end
	l.countdown();
	check(Pol(l, 1) == "désactivés" and Pol(l, 2) == "désactivés", "verdict périmé ignoré : " .. tostring(Pol(l, 1)) .. ", " .. tostring(Pol(l, 2)));
	check(#l.chat >= 1 and l.chat[1].text:find("The host does not have BetterGameExperience", 1, true), "un client prévient");
end

-- 7. Hotseat : rien.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } }, { hotseat = true });
	l.open();
	l.countdown();
	check(l.verdict() == nil and #l.chat == 0, "hotseat : rien");
end

-- 8. Migration d'hôte : le nouvel hôte tire son jeton, les autres se réannoncent avec.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Zoé" } });
	l.open();
	l.host = 1;
	for _, m in pairs(l.machines) do m.events.MultiplayerHostMigrated.Fire(1); end
	local jeton = l.machines[1].values[1].BGD_VERSION:match("^.-@(.-)#");
	check(l.machines[2].values[2].BGD_VERSION:match("^.-@(.-)#") == jeton, "Zoé reprend le jeton du nouvel hôte");
	check(l.actif() == "1", "verdict du nouvel hôte : 1");
end

-- 9. Un joueur qui arrive plus tard : le verdict passe à 0 dès son arrivée.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob", proxy = false, absent = true } });
	l.open();
	check(l.actif() == "1", "avant l'arrivée : 1");
	l.machines[0].env.Network.IsPlayerConnected = function() return true; end
	l.machines[0].events.MultiplayerPlayerConnected.Fire(1);
	check(l.actif() == "0", "après l'arrivée de Bob sans proxy : 0");
end

-- 11. Proxy de démarrage présent, mais correctifs POL indisponibles sur cette machine : Bob ne
-- s'annonce pas, compte comme sans BetterGameExperience, et n'active rien chez lui.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob", indispo = "proxys désactivés (actif=off)" } });
	l.machines[1].pol = true;  -- reste d'une partie solo
	l.open();
	check(l.actif() == "0", "Bob indisponible : verdict 0");
	check(l.machines[1].values[1].BGD_VERSION == nil, "Bob ne s'annonce pas");
	l.countdown();
	check(LastChat(l):find("Without BetterGameExperience: Bob", 1, true), "Bob listé : " .. LastChat(l));
	check(Pol(l, 0) == "désactivés" and Pol(l, 1) == "désactivés", "POL coupés chez tous, Bob compris");
	check(l.machines[1].log:find("pas d'annonce : proxys désactivés", 1, true), "raison au journal de Bob");
end

-- 12. Un salon réutilise l'état : une partie avec tous équipés, puis un salon où il manque un joueur.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } });
	l.open();
	l.countdown();
	check(Pol(l, 0) == "actifs" and Pol(l, 1) == "actifs", "premier salon : actifs");
	l.open();
	check(Pol(l, 0) == "actifs", "réouverture, tous encore là : actifs");
end

-- La partie démarre : les salons se cachent, l'hôte charge le relais de InGame.lua.
local function Lancer(l)
	for _, m in pairs(l.machines) do
		m.cache = true;
		m.events.LoadScreenContentReady.Fire();
	end
	local hote = l.machines[l.host];
	hote.env.Civ6Proxy_PolActifs = function() return hote.pol and 1 or 0; end
	assert(load(PARTIE, "=partie.lua", "t", hote.env))();
end

-- 13. Reconnexion en cours de partie d'un joueur équipé : nouveau jeton, que l'hôte relaie ; il
-- conclut comme les autres.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Zoé" } });
	l.open();
	l.countdown();
	Lancer(l);
	local bob = l.machines[1];
	bob.cache = false;
	bob.luaEvents.JoiningRoom_ShowStagingRoom.Fire();
	check(Pol(l, 1) == "actifs", "Bob reconnecté : actifs (" .. Pol(l, 1) .. ")");
	check(l.machines[0].log:find("partie : verdict relayé", 1, true), "relais journalisé chez l'hôte");
	check(#l.chat == 1, "pas de message pour une reconnexion équipée");
end

-- 13a. Host migration in game: the new host, a client at launch, takes the verdict over; players
-- who join afterwards, the old host among them, conclude like everyone else.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Zoé" } });
	l.open();
	l.countdown();
	Lancer(l);
	local bob = l.machines[1];
	check(bob.values[1].BGD_VERDICT == nil, "a client has no verdict of its own");
	bob.env.Civ6Proxy_PolActifs = function() return bob.pol and 1 or 0; end
	assert(load(PARTIE, "=partie.lua", "t", bob.env))();
	l.host = 1;
	for _, m in pairs(l.machines) do m.events.MultiplayerHostMigrated.Fire(1); end
	local jh = bob.values[1].BGD_VERSION:match("@(.-)#");
	local pris = bob.values[1].BGD_VERDICT;
	check(pris ~= nil and pris:find("^0%.1%.0@" .. jh .. ":1:") ~= nil, "new host: verdict taken over (" .. tostring(pris) .. ")");
	check(bob.log:find("verdict taken over as the new host", 1, true) ~= nil, "taking over logged");
	check(bob.pol == true, "new host: state unchanged");
	for id = 0, 2, 2 do
		local m = l.machines[id];
		m.cache = false;
		m.luaEvents.JoiningRoom_ShowStagingRoom.Fire();
		check(m.pol == true, "player " .. id .. " joining after the migration: on");
		local perso = m.values[id].BGD_VERSION:match("#(.*)$");
		check(bob.values[1].BGD_VERDICT:find(perso, 1, true) ~= nil, "player " .. id .. ": token relayed by the new host");
	end
	local avant = bob.values[1].BGD_VERDICT;
	bob.events.PlayerInfoChanged.Fire(2);
	check(bob.values[1].BGD_VERDICT == avant, "taken over once");
	-- A game launched with POL off: the verdict taken over says off, nobody is turned on.
	local o = NewLobby({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Léo", proxy = false } });
	o.open();
	o.countdown();
	Lancer(o);
	local b = o.machines[1];
	b.env.Civ6Proxy_PolActifs = function() return b.pol and 1 or 0; end
	assert(load(PARTIE, "=partie.lua", "t", b.env))();
	o.host = 1;
	b.events.MultiplayerHostMigrated.Fire(1);
	check(tostring(b.values[1].BGD_VERDICT):find(":0:", 1, true) ~= nil and b.pol ~= true, "POL off at launch: taken over as off");
end

-- 13b. The host's final verdict reaches a client after its lobby was hidden for the launch (too late
-- for PlayerInfoChanged): at load, the launch data decides, the same as everyone else.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Zoé" } });
	l.open();
	local z = l.machines[2];
	local final = z.values[0].BGD_VERDICT;
	local perso = z.values[2].BGD_VERSION:match("#(.*)$");
	local i, j = final:find(perso, 1, true);
	z.values[0].BGD_VERDICT = final:sub(1, i - 1) .. "autre" .. final:sub(j + 1);
	z.events.PlayerInfoChanged.Fire(0);
	l.countdown();
	check(Pol(l, 2) == "désactivés", "stale verdict at the countdown: Zoé off (" .. Pol(l, 2) .. ")");
	z.cache = true;
	z.values[0].BGD_VERDICT = final;
	local said = #l.tout;
	z.events.PlayerInfoChanged.Fire(0);
	check(z.pol == true, "verdict that arrives while the lobby is hidden for the launch: on");
	check(#l.tout == said, "hidden lobby: nothing said");
	-- A verdict off, or without our token, never turns a hidden lobby off or on.
	z.values[0].BGD_VERDICT = final:gsub(":1:", ":0:");
	z.events.PlayerInfoChanged.Fire(0);
	check(z.pol == true, "hidden lobby: never turned off");
	-- The same verdict arriving during the load instead (queued): decided at the load screen.
	z.pol = false;
	z.values[0].BGD_VERDICT = final;
	-- The load screen of each machine, with that machine's copy of the player configurations.
	local function Charger(m, reseau, fermeture)
		local ev = NewEvent();
		local env = setmetatable({
			Events = { LoadScreenContentReady = ev, LoadScreenClose = fermeture or NewEvent() },
			GameConfiguration = {
				IsNetworkMultiplayer = function() return reseau ~= false; end,
				IsHotseat = function() return false; end,
				IsPlayByCloud = function() return false; end,
			},
			Network = { GetLocalPlayerID = function() return m.id; end, GetGameHostPlayerID = function() return l.host; end },
			PlayerConfigurations = setmetatable({}, { __index = function(_, pid)
				local v = m.values[pid];
				return v and { GetValue = function(_, k) return v[k]; end };
			end }),
			Civ6Proxy_FixerPol = function(a) m.pol = (a == 1); end,
			Civ6Proxy_Journal = function(t) m.log = (m.log or "") .. t .. "\n"; end,
		}, { __index = _G });
		assert(load(CHARGEMENT, "=chargement.lua", "t", env))();
		ev.Fire();
	end
	for _, m in pairs(l.machines) do Charger(m); end
	check(z.pol == true and l.machines[0].pol == true and l.machines[1].pol == true, "at load: on, like everyone else");
	check(z.log:find("load: POL fixes on (launch data)", 1, true) ~= nil, "decision at load logged");
	-- A verdict that does not name this machine, or is off, turns nothing on.
	z.pol = false;
	z.values[0].BGD_VERDICT = final:sub(1, i - 1) .. "autre" .. final:sub(j + 1);
	Charger(z);
	check(z.pol == false, "at load, verdict without our token: stays off");
	z.values[0].BGD_VERDICT = final:gsub(":1:", ":0:");
	Charger(z);
	check(z.pol == false, "at load, verdict off: stays off");
	-- The verdict arrives between the end of the load and the closing of the load screen.
	local fermeture = NewEvent();
	z.values[0].BGD_VERDICT = final:sub(1, i - 1) .. "autre" .. final:sub(j + 1);
	Charger(z, true, fermeture);
	check(z.pol == false, "verdict not there yet when the game is loaded: off");
	z.values[0].BGD_VERDICT = final;
	fermeture.Fire();
	check(z.pol == true, "verdict there when the load screen closes: on");
end

-- 13c. With the lobby's timer: a line that may be one message early waits a few ticks, and is not
-- said when the verdict arrives meanwhile; a host without BGE is still reported.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Zoé" } }, { controles = true });
	l.open();
	l.tic();
	local z = l.machines[2];
	local final = z.values[0].BGD_VERDICT;
	local perso = z.values[2].BGD_VERSION:match("#(.*)$");
	local i, j = final:find(perso, 1, true);
	z.values[0].BGD_VERDICT = final:sub(1, i - 1) .. "autre" .. final:sub(j + 1);
	z.events.PlayerInfoChanged.Fire(0);
	l.countdown();
	check(#l.chat == 1 and l.chat[1].from == 0, "late verdict: only the host's line at the countdown");
	z.values[0].BGD_VERDICT = final;
	z.events.PlayerInfoChanged.Fire(0);
	l.tic(6);
	check(#l.chat == 1, "late verdict arrived: no false line from the client");
	check(Pol(l, 2):find("actifs") ~= nil and z.pol == true, "late verdict arrived: Zoé on");

	local s = NewLobby({ { nom = "Hôte", proxy = false }, { nom = "Bob" } }, { controles = true });
	s.open();
	s.tic();
	s.countdown();
	check(#s.chat == 0, "host without BGE: not said at once");
	s.tic(4);
	check(#s.chat == 1 and s.chat[1].text:find("The host does not have BetterGameExperience", 1, true) ~= nil, "host without BGE: said after the delay");
	s.tic(4);
	check(#s.chat == 1, "host without BGE: said once");

	-- The host misses a player: said after the delay, or at the launch if it comes first.
	local h = NewLobby({ { nom = "Hôte" }, { nom = "Bob", proxy = false } }, { controles = true, avant = function(env)
		env.Network.LaunchGame = function() end
	end });
	h.open();
	h.tic();
	h.countdown();
	check(#h.chat == 0, "host, player without BGE: not said at once");
	h.machines[0].env.Network.LaunchGame();
	check(#h.chat == 1 and h.chat[1].text:find("Without BetterGameExperience: Bob", 1, true) ~= nil, "host: said at the launch at the latest");
	h.tic(6);
	check(#h.chat == 1, "host: said once");

	-- Joining a game in progress: the client says nothing about the host.
	local g = NewLobby({ { nom = "Hôte", proxy = false }, { nom = "Bob" } });
	g.machines[1].env.Network.IsPlayerHotJoining = function() return true; end
	g.open();
	g.countdown();
	check(#g.chat == 0, "game in progress: no line about the host");
	check(g.machines[1].pol ~= true, "game in progress: off until the host's verdict names this machine");
end

-- 13d. A game version without address table: said to everyone on arrival, after the announcement.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } }, { lang = "en_US", avant = function(env)
		env.Civ6Proxy_ExeInconnu = function() return env.Network.GetLocalPlayerID() == 1 and 1 or 0; end
	end });
	l.open();
	local n, text = 0, "";
	for _, c in ipairs(l.chat) do
		if c.text:find("is not supported by BGE", 1, true) then n = n + 1; text = c.text; end
	end
	check(n == 1 and text == "[COLOR_RED]BGE - Bob's game version is not supported by BGE: BGE's fixes are inactive on their PC.[ENDCOLOR]", "unknown game version said once, by that player: " .. text);
end

-- 13e. The usual case: with an unsupported game version, the machine does not announce itself
-- (Civ6Proxy_Version gives nil), and still says it to everyone.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob", indispo = "jeu 1.0.12.72 inconnu" } }, { lang = "en_US", avant = function(env)
		env.Civ6Proxy_ExeInconnu = function() return env.Network.GetLocalPlayerID() == 1 and 1 or 0; end
	end });
	l.open();
	local n = 0;
	for _, c in ipairs(l.chat) do
		if c.from == 1 and c.text:find("is not supported by BGE", 1, true) then n = n + 1; end
	end
	check(n == 1, "unsupported version said once, without an announcement (" .. n .. ")");
	check(#l.annonces == 1 and l.annonces[1].from == 0, "only the host announces itself");
	check(l.machines[1].values[1] == nil or l.machines[1].values[1].BGD_VERSION == nil, "Bob does not announce a version");
end

-- 14. En cours de partie, correctifs POL actifs : un joueur sans proxy arrive. L'hôte prévient une
-- fois, quand il est prêt.
do
	local joueurs = { { nom = "Hôte" }, { nom = "Bob" }, { nom = "Léo", proxy = false, absent = true } };
	local l = NewLobby(joueurs);
	l.open();
	l.countdown();
	Lancer(l);
	local hote = l.machines[0];
	joueurs[3].absent = false;
	hote.events.MultiplayerPlayerConnected.Fire(2);
	check(#l.chat == 1, "pas encore prêt : pas de message");
	joueurs[3].pret = true;
	hote.events.PlayerInfoChanged.Fire(2);
	hote.events.PlayerInfoChanged.Fire(2);
	check(#l.chat == 2 and LastChat(l):find("^%[COLOR_RED%]BGE %- Léo: joined without BetterGameExperience"), "message de l'hôte : " .. LastChat(l));
	check(Pol(l, 0) == "actifs", "l'état ne change pas en pleine partie");
end

-- The host can reload everyone (reload_all): the POL bits are lowered for everyone at that reload.
-- `n.baisses` counts the requests (Civ6Proxy_BaisserBitsPol).
local function Recharge(l, peut)
	local hote = l.machines[l.host];
	local n = { baisses = 0 };
	hote.env.Civ6Proxy_ReloadAllReady = function() return peut == false and 0 or 1; end
	hote.env.Civ6Proxy_BaisserBitsPol = function() n.baisses = n.baisses + 1; return 1; end
	return n;
end

-- The load screen of a machine in game (a reload of everyone), with its copy of the configurations.
local function ChargerPartie(l, m)
	local ev = NewEvent();
	local env = setmetatable({
		Events = { LoadScreenContentReady = ev, LoadScreenClose = NewEvent() },
		GameConfiguration = {
			IsNetworkMultiplayer = function() return true; end,
			IsHotseat = function() return false; end,
			IsPlayByCloud = function() return false; end,
		},
		Network = { GetLocalPlayerID = function() return m.id; end, GetGameHostPlayerID = function() return l.host; end },
		PlayerConfigurations = setmetatable({}, { __index = function(_, pid)
			local v = m.values[pid];
			return v and { GetValue = function(_, k) return v[k]; end };
		end }),
		Civ6Proxy_FixerPol = function(a) m.pol = (a == 1); end,
		Civ6Proxy_FixerDeparts = function(a) m.departs = (a == 1); end,
		Civ6Proxy_NiveauDeparts = function() return 1; end,
		-- The machine's own bits native (none on a Mac without bits).
		Civ6Proxy_FixerPolBits = m.env.Civ6Proxy_FixerPolBits,
		Civ6Proxy_Journal = function(t) m.log = (m.log or "") .. t .. "\n"; end,
	}, { __index = _G });
	assert(load(CHARGEMENT, "=chargement.lua", "t", env))();
	ev.Fire();
end

-- 15. Correctifs POL coupés pour la partie : l'arrivée d'un joueur sans proxy ne change rien.
do
	local joueurs = { { nom = "Hôte" }, { nom = "Bob", proxy = false }, { nom = "Léo", proxy = false, absent = true } };
	local l = NewLobby(joueurs);
	l.open();
	l.countdown();
	Lancer(l);
	joueurs[3].absent, joueurs[3].pret = false, true;
	l.machines[0].events.PlayerInfoChanged.Fire(2);
	check(#l.chat == 1, "POL coupés : pas d'avertissement en partie");
end

-- 15 bis. En pleine partie, une migration d'hôte ou une connexion ne rouvre pas le salon : l'état
-- reste celui du lancement sur chaque machine.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Zoé" } });
	l.open();
	l.countdown();
	Lancer(l);
	l.host = 1;
	for _, m in pairs(l.machines) do
		m.events.MultiplayerHostMigrated.Fire(1);
		m.events.MultiplayerPlayerConnected.Fire(2);
	end
	for id = 0, 2 do check(Pol(l, id) == "actifs", "migration en partie, machine " .. id .. " : " .. Pol(l, id)); end
end

-- 16. Écran de chargement : actifs en solo et en hotseat, inchangé en réseau. Partie en réseau en
-- direct dite au proxy de GameCore : oui en réseau, non en solo, en hotseat et en PlayByCloud.
do
	for _, cas in ipairs({
		{ reseau = false, attendu = true, direct = 0 },
		{ reseau = false, hotseat = true, attendu = true, direct = 0 },
		{ reseau = true, attendu = false, direct = 1 },
		{ reseau = true, cloud = true, attendu = false, direct = 0 },
	}) do
		local etat, direct = false, nil;
		local ev = NewEvent();
		local env = setmetatable({
			Events = { LoadScreenContentReady = ev, LoadScreenClose = NewEvent() },
			GameConfiguration = {
				IsNetworkMultiplayer = function() return cas.reseau; end,
				IsHotseat = function() return cas.hotseat == true; end,
				IsPlayByCloud = function() return cas.cloud == true; end,
			},
			Network = { GetLocalPlayerID = function() return 0; end, GetGameHostPlayerID = function() return 0; end },
			PlayerConfigurations = {},
			Civ6Proxy_FixerPol = function(a) etat = (a == 1); end,
			Civ6Proxy_PartieReseau = function(a) direct = a; end,
			Civ6Proxy_Journal = function() end,
		}, { __index = _G });
		assert(load(CHARGEMENT, "=chargement.lua", "t", env))();
		ev.Fire();
		check(etat == cas.attendu, "chargement, réseau " .. tostring(cas.reseau));
		check(direct == cas.direct, "partie en réseau en direct, réseau " .. tostring(cas.reseau) .. ", hotseat "
			.. tostring(cas.hotseat) .. ", cloud " .. tostring(cas.cloud) .. " : " .. tostring(direct));
	end
end

-- 16b. Option de partie « Fair Wonders & Great People (BGE) » : posée à chaque chargement, à 0 aussi.
do
	local etat = nil;  -- la native du proxy, commune à toutes les parties du même lancement
	-- Une partie chargée. `valeur` : BGD_PRIORITES_TOUR dans sa configuration (nil : clé absente).
	local function Partie(cas)
		local pret, fin, log = NewEvent(), NewEvent(), {};
		local env = setmetatable({
			Events = { LoadScreenContentReady = pret, LoadScreenClose = fin },
			GameConfiguration = {
				IsNetworkMultiplayer = function() return cas.reseau ~= false; end,
				IsHotseat = function() return cas.hotseat == true; end,
				IsPlayByCloud = function() return cas.cloud == true; end,
				-- Comme le jeu : une clé absente ne rend aucune valeur, pas nil.
				GetValue = function(cle)
					if cas.illisible then error("illisible"); end
					if cle == "BGD_PRIORITES_TOUR" and cas.valeur ~= nil then return cas.valeur; end
				end,
			},
			Network = {
				GetLocalPlayerID = function() if cas.erreur then error("ailleurs"); end return 1; end,
				GetGameHostPlayerID = function() return 0; end,
			},
			PlayerConfigurations = {},
			Civ6Proxy_FixerPol = function() end,
			Civ6Proxy_PartieReseau = function() if cas.erreur then error("ailleurs"); end end,
			Civ6Proxy_Journal = function(t) table.insert(log, t); end,
		}, { __index = _G });
		if not cas.ancien then env.Civ6Proxy_PrioritesTour = function(a) etat = a; end; end
		assert(load(CHARGEMENT, "=chargement.lua", "t", env))();
		pret.Fire();
		local auChargement = etat;
		fin.Fire();
		return auChargement, etat, log;
	end
	local function Attendu(cas, valeur, quoi)
		local a, b, log = Partie(cas);
		check(a == valeur and b == valeur, "merveilles et personnages, " .. quoi .. " : " .. tostring(a) .. ", " .. tostring(b));
		return log;
	end
	Attendu({}, 0, "option absente de la partie");
	Attendu({ valeur = true }, 1, "cochée");
	Attendu({ valeur = true }, 1, "rechargement de tous, cochée");
	Attendu({}, 0, "partie cochée puis partie sans l'option");
	Attendu({ valeur = 1 }, 1, "cochée (nombre, comme après une sauvegarde)");
	Attendu({ valeur = false }, 0, "partie cochée puis partie décochée");
	Attendu({ valeur = true }, 1, "cochée de nouveau");
	Attendu({ valeur = 0 }, 0, "décochée (nombre)");
	for quoi, cas in pairs({ solo = { reseau = false }, hotseat = { hotseat = true }, PlayByCloud = { cloud = true },
		["hotseat hors réseau"] = { reseau = false, hotseat = true } }) do
		Attendu({ valeur = true }, 1, "avant " .. quoi);
		cas.valeur = true;
		Attendu(cas, 0, quoi);
	end
	local log = Attendu({ valeur = true, erreur = true }, 1, "erreur ailleurs dans le bloc");
	check(table.concat(log, "\n"):find("chargement : erreur", 1, true) ~= nil, "l'erreur d'ailleurs a bien eu lieu");
	log = Attendu({ valeur = true, illisible = true }, 0, "configuration illisible");
	check(table.concat(log, "\n"):find("BGD_PRIORITES_TOUR illisible", 1, true) ~= nil, "configuration illisible : journalisé");
	etat = "intact";
	Attendu({ valeur = true, ancien = true }, "intact", "sans la native (ancien proxy) : rien, sans erreur");

	-- Le salon remet à 0 à son ouverture, chez l'hôte comme chez un joueur qui rejoint une partie en
	-- cours ; le chargement la pose ensuite, et les événements reçus en partie n'y touchent plus.
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } }, { priorites = true });
	for _, m in pairs(l.machines) do m.priorites = 1; end
	l.open();
	check(l.machines[0].priorites == 0 and l.machines[1].priorites == 0, "salon ouvert : remise à 0, même cochée");
	l.countdown();
	Lancer(l);
	local bob = l.machines[1];
	bob.luaEvents.JoiningRoom_ShowStagingRoom.Fire();
	check(bob.priorites == 0, "Bob revient par le salon : 0 jusqu'au chargement");
	etat = bob.priorites;
	check(Partie({ valeur = true }) == 1, "arrivée en cours de partie : cochée au chargement");
	local hote = l.machines[0];
	hote.priorites = 1;
	hote.events.PlayerInfoChanged.Fire(1);
	hote.events.MultiplayerPlayerConnected.Fire(1);
	hote.events.MultiplayerHostMigrated.Fire(1);
	check(hote.priorites == 1, "en partie : arrivée, migration d'hôte, rien ne la remet à 0");
end

-- 16c. Option de partie « Minimum War Duration (BGE) » : un entier, posé en texte à chaque chargement,
-- "0" aussi. La liste des valeurs admises est tenue par le proxy (proxy/src/duree_guerre_regle.rs).
do
	local etat = nil;  -- la native du proxy, commune à toutes les parties du même lancement
	local function Partie(cas)
		local pret, fin, log = NewEvent(), NewEvent(), {};
		local env = setmetatable({
			Events = { LoadScreenContentReady = pret, LoadScreenClose = fin },
			GameConfiguration = {
				IsNetworkMultiplayer = function() return cas.reseau ~= false; end,
				IsHotseat = function() return cas.hotseat == true; end,
				IsPlayByCloud = function() return cas.cloud == true; end,
				GetValue = function(cle)
					if cas.illisible and cle == "BGD_DUREE_GUERRE" then error("illisible"); end
					if cle == "BGD_DUREE_GUERRE" and cas.valeur ~= nil then return cas.valeur; end
				end,
			},
			Network = { GetLocalPlayerID = function() return 1; end, GetGameHostPlayerID = function() return 0; end },
			PlayerConfigurations = {},
			Civ6Proxy_FixerPol = function() end,
			Civ6Proxy_Journal = function(t) table.insert(log, t); end,
		}, { __index = _G });
		if not cas.ancien then env.Civ6Proxy_DureeGuerre = function(v) etat = v; end; end
		if cas.aChaud ~= nil then
			env.ContextPtr = { IsHotLoad = function() return cas.aChaud; end };
			etat = "0"; -- Le proxy vient de compiler LoadScreen.lua (salon.rs, macos_pol.rs).
		end
		local avant = etat;
		assert(load(CHARGEMENT, "=chargement.lua", "t", env))();
		-- Rechargement à chaud en pleine partie : les événements du chargement ne reviennent pas.
		if cas.aChaud then return etat; end
		check(etat == avant, "durée de guerre : rien n'est posé avant LoadScreenContentReady");
		pret.Fire();
		local auChargement = etat;
		fin.Fire();
		return auChargement, etat, log;
	end
	local function Attendu(cas, valeur, quoi)
		local a, b, log = Partie(cas);
		check(a == valeur and b == valeur, "durée de guerre, " .. quoi .. " : " .. tostring(a) .. ", " .. tostring(b));
		return log;
	end
	Attendu({}, "0", "option absente de la partie");
	for _, v in ipairs({ 5, 10, 15, 19, 23, 30 }) do
		Attendu({ valeur = v }, tostring(v), "valeur " .. v);
	end
	check(Partie({ valeur = 10, aChaud = true }) == "10", "durée de guerre : reposée après un rechargement à chaud");
	Attendu({ valeur = 10, aChaud = false }, "10", "chargement normal, posée par l'événement");
	Attendu({ valeur = 10.0 }, "10", "nombre à virgule entier, comme HavokScript : pas « 10.0 »");
	Attendu({ valeur = "19" }, "19", "texte");
	Attendu({}, "0", "partie à 12 tours puis sauvegarde sans l'option");
	Attendu({ valeur = 10 }, "10", "sauvegarde à 8 tours");
	Attendu({ valeur = 0 }, "0", "partie à 8 tours puis partie par défaut");
	for _, v in ipairs({ true, false, "x", 10.5, 0 / 0, 1 / 0 }) do
		Attendu({ valeur = 10 }, "10", "avant une valeur invalide");
		Attendu({ valeur = v }, "0", "valeur invalide " .. tostring(v));
	end
	for quoi, cas in pairs({ solo = { reseau = false }, hotseat = { hotseat = true }, PlayByCloud = { cloud = true },
		["hotseat hors réseau"] = { reseau = false, hotseat = true } }) do
		Attendu({ valeur = 10 }, "10", "avant " .. quoi);
		cas.valeur = 10;
		Attendu(cas, "0", quoi);
	end
	Attendu({ valeur = 10 }, "10", "avant une configuration illisible");
	local log = Attendu({ valeur = 10, illisible = true }, "0", "configuration illisible");
	check(table.concat(log, "\n"):find("BGD_DUREE_GUERRE illisible", 1, true) ~= nil, "durée de guerre illisible : journalisé");
	etat = "intact";
	Attendu({ valeur = 10, ancien = true }, "intact", "sans la native (ancien proxy) : rien, sans erreur");

	-- Remise à 0 à l'ouverture du salon, chez l'hôte comme chez un joueur qui rejoint.
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } }, { guerre = 10 });
	for _, m in pairs(l.machines) do m.guerre = "10"; end
	l.open();
	check(l.machines[0].guerre == "0" and l.machines[1].guerre == "0", "salon ouvert : durée de guerre remise à 0");
	l.countdown();
	Lancer(l);
	local bob = l.machines[1];
	bob.luaEvents.JoiningRoom_ShowStagingRoom.Fire();
	check(bob.guerre == "0", "Bob revient par le salon : 0 jusqu'au chargement");
	check(Partie({ valeur = 10 }) == "10", "arrivée en cours de partie : posée au chargement");
	local hote = l.machines[0];
	hote.guerre = "10";
	hote.events.PlayerInfoChanged.Fire(1);
	hote.events.MultiplayerPlayerConnected.Fire(1);
	hote.events.MultiplayerHostMigrated.Fire(1);
	check(hote.guerre == "10", "en partie : arrivée, migration d'hôte, la durée de guerre reste");
end

-- 17. Diagnostic du bouton Prêt : une ligne à l'apparition de l'erreur d'un joueur, rien tant
-- qu'elle dure, une ligne quand elle est levée ; le bouton d'origine est toujours appelé.
do
	local log, appels, erreur = {}, 0, nil;
	local leader = { Domain = "Players:Expansion2_Players", Values = { { Value = "LEADER_A" } } };
	local env = setmetatable({
		UpdateReadyButton = function() appels = appels + 1; end,
		GetPlayerParameterError = function(id) if id == 1 then return erreur; end end,
		GetGameParametersError = function() return nil; end,
		GetPlayerParameters = function(id) return { Parameters = { PlayerLeader = leader } }; end,
		PlayerConfigurations = { [0] = {}, [1] = {
			GetLeaderTypeName = function() return "LEADER_B"; end,
			GetSlotStatus = function() return 1; end,
			IsHuman = function() return true; end,
			IsParticipant = function() return true; end,
		} },
		GameConfiguration = {
			GetMultiplayerPlayerIDs = function() return { 0, 1 }; end,
			GetGameState = function() return 7; end,
		},
		DB = { ConfigurationChanges = function() return 12; end },
		Locale = { GetCurrentLanguage = function() return { Type = "fr_FR" }; end, Lookup = function(s) return s; end },
		Civ6Proxy_Journal = function(t) table.insert(log, t); end,
	}, { __index = _G });
	assert(load(BLOCK, "=salon.lua", "t", env))();
	local n = #log;
	env.UpdateReadyButton();
	check(appels == 1 and #log == n, "diag : rien sans erreur");
	erreur = { Id = "MissingDomainValue" };
	env.UpdateReadyButton();
	env.UpdateReadyButton();
	local l = log[n + 1] or "";
	check(#log == n + 1 and l:find("joueur 1 : erreur MissingDomainValue/nil", 1, true)
		and l:find("dirigeant LEADER_B", 1, true) and l:find("1 valeurs, dirigeant absent", 1, true)
		and l:find("base 12", 1, true), "diag : erreur décrite une fois (" .. l .. ")");
	erreur = nil;
	env.UpdateReadyButton();
	check(#log == n + 2 and log[n + 2]:find("joueur 1 : erreur levée", 1, true) and appels == 4, "diag : erreur levée");
end

-- 17b. Partie chargée rejointe : une civilisation majeure dont le dirigeant est hors de la liste
-- (paramètres créés avant les dirigeants des DLC et des mods) fait reconstruire la liste des
-- joueurs au tic suivant, une fois par état de la base de configuration ; pas une cité-État.
do
	local base, construites, erreurs = 6599, 0, {};
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } }, { controles = true, avant = function(env)
		env.UpdateReadyButton = function() end;
		env.GetPlayerParameterError = function(id) return erreurs[id]; end;
		env.GetGameParametersError = function() return nil; end;
		env.GetPlayerParameters = function() return { Parameters = { PlayerLeader = { Domain = "Players:StandardPlayers", Values = {} } } }; end;
		env.BuildPlayerList = function() construites = construites + 1; end;
		env.DB = { ConfigurationChanges = function() return base; end, ConfigurationQuery = function() return {}; end };
	end });
	l.open();
	local bob = l.machines[1];
	erreurs[1] = { Id = "MissingDomainValue" };
	bob.env.UpdateReadyButton();
	check(construites == 0, "reconstruction : pas pendant UpdateReadyButton");
	l.tic(1);
	check(construites == 1 and bob.log:find("dirigeant hors de la liste, liste des joueurs reconstruite (base 6599)", 1, true),
		"reconstruction : au tic suivant (" .. construites .. ")");
	bob.env.UpdateReadyButton();
	l.tic(2);
	check(construites == 1, "reconstruction : une seule fois par état de la base");
	base = 6600;
	bob.env.UpdateReadyButton();
	l.tic(1);
	check(construites == 2, "reconstruction : à nouveau quand la base a changé");
	erreurs[1] = { Id = "InvalidDomainValue" };
	base = 6601;
	bob.env.UpdateReadyButton();
	l.tic(1);
	check(construites == 2, "reconstruction : pas pour une autre erreur");
end

-- 18. Cité-État d'une partie chargée : son dirigeant hors liste ne bloque plus Prêt ; une
-- civilisation majeure dans le même cas, ou une autre erreur de cité-État, si.
do
	local FULL, MINOR = 101, 202;
	local log = {};
	local erreurs = {
		[1] = { Id = "MissingDomainValue" },
		[8] = { Id = "MissingDomainValue" },
		[9] = { Id = "InvalidDomainValue", Reason = "LOC_X" },
	};
	local function Pc(niveau) return { GetCivilizationLevelTypeID = function() return niveau; end }; end
	local env = setmetatable({
		GetPlayerParameterError = function(id) return erreurs[id]; end,
		CivilizationLevelTypes = { CIVILIZATION_LEVEL_FULL_CIV = FULL },
		PlayerConfigurations = { [1] = Pc(FULL), [8] = Pc(MINOR), [9] = Pc(MINOR) },
		GameConfiguration = { GetMultiplayerPlayerIDs = function() return {}; end },
		Locale = { GetCurrentLanguage = function() return { Type = "fr_FR" }; end, Lookup = function(s) return s; end },
		Civ6Proxy_Journal = function(t) table.insert(log, t); end,
	}, { __index = _G });
	assert(load(BLOCK, "=salon.lua", "t", env))();
	local n = #log;
	check(env.GetPlayerParameterError(8) == nil, "cité-État : dirigeant hors liste ignoré");
	env.GetPlayerParameterError(8);
	check(#log == n + 1 and log[n + 1]:find("joueur 8", 1, true), "cité-État : journalisé une fois");
	check(env.GetPlayerParameterError(1) == erreurs[1], "civilisation majeure : erreur gardée");
	check(env.GetPlayerParameterError(9) == erreurs[9], "cité-État, autre erreur : gardée");
end

-- 19. Annonce d'arrivée : chaque machine équipée et active dit à tous sa version, une fois par
-- ouverture (sans Network.GetSessionID) ; pas la machine désactivée, ni à une migration d'hôte ; rien en hotseat.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob", version = "0.0.9" }, { nom = "Zoé", indispo = "actif=off" }, { nom = "Léo", proxy = false } }, { lang = "en_US" });
	l.open();
	check(#l.annonces == 2, "deux annonces (" .. #l.annonces .. ")");
	check(l.annonces[1].from == 0 and l.annonces[1].text == "[COLOR_GREEN]BGE - Hôte has BetterGameExperience 0.1.0 enabled.[ENDCOLOR]", "annonce de l'hôte : " .. tostring(l.annonces[1] and l.annonces[1].text));
	check(l.annonces[2].from == 1 and l.annonces[2].text:find("Bob has BetterGameExperience 0.0.9 enabled.", 1, true), "version exacte de Bob");
	check(l.annonces[1].target == -1, "pour tous");
	l.host = 1;
	for _, m in pairs(l.machines) do m.events.MultiplayerHostMigrated.Fire(1); end
	check(#l.annonces == 2, "pas de nouvelle annonce à une migration");
	-- A lobby entered again goes through JoiningRoom.lua, the host's too.
	for _, m in pairs(l.machines) do m.luaEvents.JoiningRoom_ShowStagingRoom.Fire(); end
	check(#l.annonces == 4, "nouvelle ouverture : nouvelles annonces");
	local h = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } }, { hotseat = true });
	h.open();
	check(#h.annonces == 0, "hotseat : pas d'annonce");
	-- Traduite à l'arrivée chez un joueur français.
	local env = setmetatable({ Locale = { GetCurrentLanguage = function() return { Type = "fr_FR" }; end } }, { __index = _G });
	assert(load(ReadFile(dir .. "/../../textes/bgd_textes.lua") .. ReadFile(dir .. "/../../textes/bgd_texte.lua"), "=t", "t", env))();
	check(env.BGD_TxtChat(l.annonces[1].text) == "[COLOR_GREEN]BGE - Hôte a BetterGameExperience 0.1.0 activé.[ENDCOLOR]", "annonce traduite : " .. tostring(env.BGD_TxtChat(l.annonces[1].text)));
end

-- 20. Avec le minuteur : l'annonce attend le premier tic.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } }, { controles = true });
	l.open();
	check(#l.annonces == 0, "pas d'annonce avant le premier tic");
	l.tic();
	check(#l.annonces == 2, "annonces au premier tic");
	l.tic(3);
	check(#l.annonces == 2, "une seule fois");
end

-- 20b. Une seule annonce par session réseau : le salon rouvert dans la même session (l'hôte à la
-- création, un joueur qui revient) ne redit pas bonjour ; une nouvelle session, si.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } });
	local session = 7;
	for _, m in pairs(l.machines) do m.env.Network.GetSessionID = function() return session; end end
	l.open();
	check(#l.annonces == 2, "session 7 : deux annonces (" .. #l.annonces .. ")");
	l.open();
	l.machines[1].luaEvents.JoiningRoom_ShowStagingRoom.Fire();
	check(#l.annonces == 2, "même session : pas de nouvelle annonce (" .. #l.annonces .. ")");
	check(l.machines[1].log:find("annonce déjà faite dans la session 7", 1, true), "journalisé");
	session = 8;
	l.open();
	check(#l.annonces == 4, "nouvelle session : nouvelles annonces (" .. #l.annonces .. ")");
end

-- 20c. Back from the lobby's Game Setup tab (HostGame_ShowStagingRoom): same lobby, so tokens and
-- POL are kept and a launch right after finds everyone on; a new lobby or session still draws new
-- tokens.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } });
	local session = 3;
	for _, m in pairs(l.machines) do m.env.Network.GetSessionID = function() return session; end end
	l.open();
	local hote, bob = l.machines[0], l.machines[1];
	local tokenHote, tokenBob = hote.values[0].BGD_VERSION, bob.values[1].BGD_VERSION;
	check(Pol(l, 1) == "actifs", "lobby open: Bob on");
	bob.luaEvents.HostGame_ShowStagingRoom.Fire();
	check(bob.values[1].BGD_VERSION == tokenBob, "client back from Game Setup: token kept (" .. tostring(bob.values[1].BGD_VERSION) .. ")");
	check(bob.pol == true, "client back from Game Setup: still on");
	check((bob.log or ""):find("back from Game Setup, tokens kept", 1, true) ~= nil, "client: logged");
	hote.luaEvents.HostGame_ShowStagingRoom.Fire();
	check(hote.values[0].BGD_VERSION == tokenHote, "host back from Game Setup: token kept");
	check(l.actif() == "1" and l.verdict():find(tokenBob:match("#(.*)$"), 1, true) ~= nil, "verdict still lists Bob (" .. tostring(l.verdict()) .. ")");
	l.countdown();
	check(Pol(l, 0) == "actifs" and Pol(l, 1) == "actifs", "launch right after: everyone on (" .. Pol(l, 0) .. ", " .. Pol(l, 1) .. ")");
	bob.luaEvents.JoiningRoom_ShowStagingRoom.Fire();
	check(bob.values[1].BGD_VERSION ~= tokenBob, "new lobby: new token");
	local tokenHote2 = hote.values[0].BGD_VERSION;
	session = 4;
	hote.luaEvents.HostGame_ShowStagingRoom.Fire();
	check(hote.values[0].BGD_VERSION ~= tokenHote2, "other session: opened as new");
	local f = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } });
	f.machines[0].luaEvents.HostGame_ShowStagingRoom.Fire();
	check(f.machines[0].values[0].BGD_VERSION ~= nil, "lobby not open yet: opened as usual");
end

-- 21. Bouton BGE Check : visible chez l'hôte actif seulement, et hors draft de MPH.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } }, { controles = true });
	l.open();
	check(not l.bouton(0):IsHidden() and l.bouton(1):IsHidden(), "bouton chez l'hôte seul");
	check(l.bouton(0).texte == "BGE CHECK" and l.bouton(0).aide ~= nil, "texte et aide du bouton");
	local d = NewLobby({ { nom = "Hôte", indispo = "actif=off" }, { nom = "Bob" } }, { controles = true });
	d.open();
	check(d.bouton(0):IsHidden(), "hôte désactivé : pas de bouton");
	local r = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } }, { controles = true, reset = "visible" });
	r.open();
	check(r.bouton(0):IsHidden(), "RESET de MPH affiché : bouton caché");
	local h = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } }, { controles = true, hotseat = true });
	h.open();
	check(h.bouton(0):IsHidden(), "hotseat : pas de bouton");
end

-- 22. BGE Check, tous à jour : demandes et réponses cachées et privées, bilan vert, pour tous.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Zoé" }, { nom = "IA", ia = true, proxy = false } }, { controles = true, lang = "en_US" });
	l.open();
	l.tic();
	l.bouton(0).callbacks[1]();
	check(#l.caches == 4, "2 demandes, 2 réponses (" .. #l.caches .. ")");
	for _, c in ipairs(l.caches) do
		check(c.target == -3, "message caché en privé : " .. c.text);
	end
	check(l.caches[1].to == 1 and l.caches[1].text:find("^%.bgd_check %w+$"), "demande à Bob : " .. l.caches[1].text);
	check(l.caches[2].to == 0 and l.caches[2].text:find("^%.bgd_version %w+ 0%.1%.0 1$"), "réponse de Bob : " .. l.caches[2].text);
	local t = LastChat(l);
	check(#l.chat == 1 and l.chat[1].from == 0 and l.chat[1].target == -1, "un bilan, de l'hôte, pour tous");
	check(t == "[COLOR_GREEN]BGE - BGE Check: every player has BetterGameExperience 0.1.0 enabled (Hôte, Bob, Zoé).[ENDCOLOR]", "bilan vert : " .. t);
	check(not l.bouton(0).inactif, "bouton de nouveau disponible");
end

-- 23. BGE Check, écarts : autre version, installé mais inactif, sans réponse (sans proxy) ; bilan
-- au délai, et en français chez un joueur français.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob", version = "0.0.9" }, { nom = "Zoé", indispo = "actif=off" }, { nom = "Léo", proxy = false }, { nom = "Max" } }, { controles = true, lang = "en_US" });
	l.open();
	l.tic();
	l.bouton(0).callbacks[1]();
	check(#l.chat == 0, "Léo ne répond pas : pas encore de bilan");
	check(l.bouton(0).inactif, "bouton grisé pendant le check");
	l.bouton(0).callbacks[1]();
	check(#l.caches == 7, "un second clic ne relance rien (" .. #l.caches .. ")");
	l.tic(11);
	check(#l.chat == 0, "pas de bilan avant le délai");
	l.tic();
	local t = LastChat(l);
	check(#l.chat == 1, "bilan au délai");
	check(t == "[COLOR_RED]BGE - BGE Check (host: 0.1.0). Same version: Hôte, Max. Other version: Bob (0.0.9). Installed but inactive: Zoé (0.1.0). No answer (without BetterGameExperience): Léo.[ENDCOLOR]", "bilan rouge : " .. t);
	local env = setmetatable({ Locale = { GetCurrentLanguage = function() return { Type = "fr_FR" }; end } }, { __index = _G });
	assert(load(ReadFile(dir .. "/../../textes/bgd_textes.lua") .. ReadFile(dir .. "/../../textes/bgd_texte.lua"), "=t", "t", env))();
	check(env.BGD_TxtChat(t) == "[COLOR_RED]BGE - BGE Check (hôte : 0.1.0). Même version : Hôte, Max. Autre version : Bob (0.0.9). Installé mais inactif : Zoé (0.1.0). Sans réponse (sans BetterGameExperience) : Léo.[ENDCOLOR]", "bilan traduit : " .. tostring(env.BGD_TxtChat(t)));
	check(not l.bouton(0).inactif, "bouton libéré après le bilan");
	l.tic(20);
	check(#l.chat == 1, "un seul bilan");
end

-- 24. Réponses refusées : jeton d'un autre check, demande qui ne vient pas de l'hôte ; un joueur
-- parti pendant le check ne bloque pas le bilan.
do
	local joueurs = { { nom = "Hôte" }, { nom = "Bob" }, { nom = "Zoé" } };
	local l = NewLobby(joueurs, { controles = true, lang = "en_US" });
	l.open();
	l.tic();
	l.machines[2].events.MultiplayerChat.Fire(1, 2, ".bgd_check abc", -3);
	check(#l.caches == 0, "demande d'un client : ignorée");
	l.coupe = true;  -- messages non remis : on les injecte à la main
	l.bouton(0).callbacks[1]();
	l.coupe = false;
	l.machines[0].events.MultiplayerChat.Fire(1, 0, ".bgd_version autre 0.1.0 1", -3);
	check(#l.chat == 0, "jeton d'un autre check : ignoré");
	local jeton = l.caches[1].text:match("^%.bgd_check (%w+)$");
	l.machines[0].events.MultiplayerChat.Fire(1, 0, ".bgd_version " .. jeton .. " 0.1.0 1", -3);
	check(#l.chat == 0, "Zoé n'a pas répondu");
	joueurs[3].absent = true;
	l.tic();
	check(#l.chat == 1 and LastChat(l):find("every player has BetterGameExperience 0.1.0 enabled (Hôte, Bob)", 1, true), "Zoé partie : bilan sans elle : " .. LastChat(l));
end

-- 25. Les messages « .bgd_ » ne s'affichent pas ; les autres passent, traduits.
do
	local recus = {};
	local env = setmetatable({
		OnChat = function(f, t, text) table.insert(recus, text); end,
		Locale = { GetCurrentLanguage = function() return { Type = "fr_FR" }; end, Lookup = function(s) return s; end },
	}, { __index = _G });
	assert(load(BLOCK, "=salon.lua", "t", env))();
	env.OnChat(1, 0, ".bgd_version j1 0.1.0 1");
	env.OnChat(1, -1, "[COLOR_GREEN]BGE - Bob has BetterGameExperience 0.1.0 enabled.[ENDCOLOR]");
	env.OnChat(1, -1, "salut");
	check(#recus == 2 and recus[1] == "[COLOR_GREEN]BGE - Bob a BetterGameExperience 0.1.0 activé.[ENDCOLOR]" and recus[2] == "salut", "chat filtré : " .. table.concat(recus, " | "));
end

-- 26. Salon de MPH : hors draft, libellé « . » vidé et tableau remonté ; draft : mise en page de MPH.
do
	local function Ctrl(cache, y, h, texte)
		local c = { cache = cache, y = y, h = h, texte = texte, calculs = 0 };
		function c:SetHide(v) self.cache = v; end
		function c:IsHidden() return self.cache; end
		function c:SetText(t) self.texte = t; end
		function c:GetText() return self.texte; end
		function c:GetOffsetY() return self.y; end
		function c:SetOffsetY(v) self.y = v; end
		function c:GetSizeY() return self.h; end
		function c:SetSizeY(v) self.h = v; end
		function c:CalculateSize() self.calculs = self.calculs + 1; end
		return c;
	end
	local grilles = 0;
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } }, { controles = true, avant = function(env)
		env.Controls.PhaseLabel = Ctrl(false, 99, 0, ".");
		env.Controls.PhaseLabel_Version = Ctrl(false, 150, 0, "v180");
		env.Controls.PrimaryPanelStack = Ctrl(false, 180, 0);
		env.Controls.HeaderStack = Ctrl(false, 161, 28);
		env.Controls.PrimaryStackGrid = Ctrl(false, 0, 320);
		env.Controls.BanPullDown = Ctrl(true, 200, 46);
		env.RealizeGridSize = function() grilles = grilles + 1; end
		env.Resize = function() env.Controls.PrimaryStackGrid.h = 300; end
	end });
	local c = l.machines[0].env.Controls;
	l.open();
	l.tic();
	check(c.PhaseLabel.texte == "", "libellé « . » vidé : " .. tostring(c.PhaseLabel.texte));
	check(c.PrimaryPanelStack.y == 128 and c.PrimaryStackGrid.h == 372 and c.PhaseLabel_Version.y == 98 and c.HeaderStack.y == 109 and grilles > 0,
		"tableau remonté : " .. c.PrimaryPanelStack.y .. " " .. c.PrimaryStackGrid.h .. " " .. c.PhaseLabel_Version.y);
	l.tic();
	check(c.PrimaryPanelStack.y == 128 and c.PrimaryStackGrid.h == 372, "une seule fois");
	l.machines[0].env.Resize();
	check(c.PrimaryStackGrid.h == 352, "redimensionnement de MPH : place rendue gardée : " .. c.PrimaryStackGrid.h);
	c.BanPullDown.cache = false;
	l.tic();
	check(c.PrimaryPanelStack.y == 180 and c.PrimaryStackGrid.h == 300 and c.PhaseLabel_Version.y == 150 and c.HeaderStack.y == 161, "draft : mise en page de MPH");
	c.BanPullDown.cache = true;
	c.PhaseLabel.texte = "FFA Phase 3: Let's Go!";
	l.tic();
	check(c.PrimaryPanelStack.y == 180, "libellé de phase écrit : mise en page de MPH");
end

-- 27. Salon du jeu de base (sans les contrôles de MPH) : rien ne bouge, pas d'erreur.
do
	local l = NewLobby({ { nom = "Hôte" } }, { controles = true });
	l.open();
	l.tic();
	check(not (l.machines[0].log or ""):find("erreur", 1, true), "salon de base : pas d'erreur");
end

do
    local l = NewLobby({ { nom = "Host" }, { nom = "Observer", ia = true, observer = true } }, {pings=true});
    l.open();
    l.countdown();
    check(Pol(l, 0) == "actifs" and Pol(l, 1) == "actifs", "observateur admis par le verdict de l’hôte");
    local mixed = NewLobby({ { nom = "Host" }, { nom = "Observer", ia = true, observer = true, proxy = false } }, {pings=true});
    mixed.open();
    mixed.countdown();
    check(Pol(mixed, 0) == "désactivés", "observateur connecté sans BGE : POL coupés");
    local off = NewLobby({ { nom="Host" }, { nom="Observer", ia=true, observer=true, proxy=false } }, {pings=false});
    off.open();
    off.countdown();
    check(Pol(off, 0) == "actifs", "signaux désactivés : les observateurs ne changent pas les autres POL");
end

-- Images et sons des signaux (mod local « BGE - Ping assets ») : jamais dans la configuration du
-- salon, ajoutés par l'hôte juste avant Network.LaunchGame si les signaux sont cochés et les POL
-- actifs ; le « Prêt » est gardé quand c'est le seul changement.
local MEDIA = "863cf39b-8e3e-4dd9-aab1-1b4d4a66dabd";
-- Configuration de partie partagée : l'hôte modifie la sienne, BroadcastGameConfig la recopie chez
-- tous et y lève GameConfigChanged, que StagingRoom.lua traite en retirant le « Prêt » local.
local function LobbyPings(joueurs, options, modsDepart)
	local partage = { mods = {} };
	for _, id in ipairs(modsDepart or { "BBG" }) do table.insert(partage.mods, id); end
	local lobby;
	options.avant = function(env)
		local m;
		for _, mm in pairs(lobby and lobby.machines or {}) do if mm.env == env then m = mm; end end
		local copie = {};
		for _, id in ipairs(partage.mods) do table.insert(copie, id); end
		env.BGD_mods = copie;
		local base = env.GameConfiguration;
		env.GameConfiguration = setmetatable({
			GetEnabledMods = function()
				local t = {};
				for _, id in ipairs(env.BGD_mods) do table.insert(t, { Id = id }); end
				return t;
			end,
			ClearEnabledMods = function() env.BGD_mods = {}; end,
			AddEnabledMods = function(id)
				assert(type(id) == "string");
				for _, x in ipairs(env.BGD_mods) do if x == id then return; end end
				table.insert(env.BGD_mods, id);
			end,
		}, { __index = base });
		env.Modding = { GetModHandle = function(id) return id == MEDIA and 42 or nil; end };
		-- `medias = false` : le proxy de démarrage n'a pas pu poser les images et sons.
		local j = joueurs[env.Network.GetLocalPlayerID() + 1];
		env.Civ6Proxy_MediasPings = function() return j.medias == false and 0 or 1; end
		env.BGD_pret = true;
		env.BGD_lances = 0;
		env.SetLocalReady = function(v) env.BGD_pret = v; end
		env.Network.LaunchGame = function()
			env.BGD_lances = env.BGD_lances + 1;
			env.BGD_modsAuLancement = #env.BGD_mods;
			for _, id in ipairs(env.BGD_mods) do if id == MEDIA then env.BGD_mediaAuLancement = true; end end
		end
		env.Network.BroadcastGameConfig = function()
			for _, d in pairs(lobby.machines) do
				if d.env ~= env then
					d.env.BGD_mods = {};
					for _, id in ipairs(env.BGD_mods) do table.insert(d.env.BGD_mods, id); end
				end
				-- Gestionnaire de StagingRoom.lua, inscrit avant le bloc, puis celui du bloc.
				d.env.SetLocalReady(false);
				d.events.GameConfigChanged.Fire();
			end
		end
		-- Comme dans le jeu : Network est en lecture seule.
		local reel = env.Network;
		env.Network = setmetatable({}, { __index = reel,
			__newindex = function() error("Attempt to modify read-only table"); end });
	end
	lobby = NewLobby(joueurs, options);
	return lobby;
end
local function Media(env)
	for _, id in ipairs(env.BGD_mods) do if id == MEDIA then return true; end end
	return false;
end

-- Tous équipés, signaux cochés : rien au salon, le mod part avec le lancement, « Prêt » gardé.
do
	local l = LobbyPings({ { nom = "Hôte" }, { nom = "Bob" } }, { pings = true });
	l.open();
	check(not Media(l.machines[0].env) and not Media(l.machines[1].env), "signaux : rien dans la configuration du salon");
	l.countdown();
	check(not Media(l.machines[0].env), "signaux : rien au début du compte à rebours");
	l.machines[0].env.Network.LaunchGame();
	local h, b = l.machines[0].env, l.machines[1].env;
	check(h.BGD_lances == 1 and h.BGD_mediaAuLancement == true and h.BGD_modsAuLancement == 2, "signaux : mod ajouté avant le lancement");
	check(Media(b), "signaux : configuration reçue par le client");
	check(h.BGD_pret == true and b.BGD_pret == true, "signaux : « Prêt » gardé chez tous");
	-- Un vrai changement de réglage retire toujours le « Prêt ».
	h.Network.BroadcastGameConfig();
	check(b.BGD_pret == false, "signaux : autre changement, « Prêt » retiré");
	-- Un second lancement n'ajoute rien de plus.
	h.Network.LaunchGame();
	check(h.BGD_modsAuLancement == 2, "signaux : ajouté une seule fois");
end

-- Un joueur sans BGE, ou signaux décochés : jamais ajouté.
do
	local l = LobbyPings({ { nom = "Hôte" }, { nom = "Bob", proxy = false } }, { pings = true });
	l.open();
	l.machines[0].env.Network.LaunchGame();
	check(l.machines[0].env.BGD_lances == 1 and not Media(l.machines[0].env), "signaux : joueur sans BGE, mod non ajouté");
	local off = LobbyPings({ { nom = "Hôte" }, { nom = "Bob" } }, { pings = false });
	off.open();
	off.machines[0].env.Network.LaunchGame();
	check(not Media(off.machines[0].env), "signaux décochés : mod non ajouté");
end

-- Images et sons absents chez un joueur (dossier du jeu non modifiable) : jamais ajoutés.
do
	local l = LobbyPings({ { nom = "Hôte" }, { nom = "Bob", medias = false } }, { pings = true });
	l.open();
	check(l.actif() == "1", "médias absents : les POL restent actifs");
	l.machines[0].env.Network.LaunchGame();
	check(l.machines[0].env.BGD_lances == 1 and not Media(l.machines[0].env), "médias absents chez un client : mod non ajouté");
	check((l.machines[0].log or ""):find("absents chez Bob", 1, true) ~= nil, "médias absents : le journal nomme le joueur");
	local h = LobbyPings({ { nom = "Hôte", medias = false }, { nom = "Bob" } }, { pings = true });
	h.open();
	h.machines[0].env.Network.LaunchGame();
	check(not Media(h.machines[0].env), "médias absents chez l'hôte : mod non ajouté");
end

-- Sauvegarde d'une partie jouée avec les signaux : l'hôte retire le mod à l'ouverture, garde les autres.
do
	local l = LobbyPings({ { nom = "Hôte" }, { nom = "Bob" } }, { pings = true }, { "BBG", MEDIA, "MPH" });
	l.open();
	local h, b = l.machines[0].env, l.machines[1].env;
	check(not Media(h) and not Media(b), "sauvegarde : mod retiré chez tous");
	check(#h.BGD_mods == 2 and h.BGD_mods[1] == "BBG" and h.BGD_mods[2] == "MPH", "sauvegarde : autres mods gardés dans l'ordre");
	h.Network.LaunchGame();
	check(Media(b), "sauvegarde : remis au lancement");
end

-- Real option eligibility wrapped around the lobby's real token/verdict exchange.
do
	local optionBlock = ReadFile(dir .. "/../src/option_partie.lua");
	local options = {pings=false, controles=true};
	options.avant = function(env)
		env.Network.IsInSession = function() return true; end;
		env.GameStateTypes = {GAMESTATE_PREGAME=0};
		env.GameConfiguration.GetGameState = function() return 0; end;
		env.Civ6Proxy_Actif = function() return 1; end;
		env.SetupParameters = {Data_DiscoverParameters=function() end,
			Parameter_GetEnabled=function() return env.Network.IsGameHost(); end};
		assert(load(optionBlock, "=option_partie.lua", "t", env))();
		env.GameSetup_RefreshParameters = function()
			env.refreshes = (env.refreshes or 0) + 1;
			env.pingEnabled = env.SetupParameters:Parameter_GetEnabled({ParameterId="BGD_TEAM_PINGS"});
			env.departEnabled = env.SetupParameters:Parameter_GetEnabled({ParameterId="BGD_DEPART_SIMULTANE"});
			env.uiEnabled = env.SetupParameters:Parameter_GetEnabled({ParameterId="BGD_INDICATEURS_OFF"});
		end;
	end;
	local players = {{nom="Host"},{nom="Peer"},{nom="Observer",observer=true,ia=true,proxy=false}};
	local l = NewLobby(players, options);
	l.open();
	local h = l.machines[0].env;
	check(l.actif() == "1" and h.departEnabled and not h.pingEnabled and h.uiEnabled,
		"native observer without BGE blocks pings before selection, not other POL or indicators");
	local refreshes = h.refreshes;
	l.tic(3);
	check(h.refreshes == refreshes, "unchanged verdict does not rebuild options each tick");
	players[3].absent = true;
	l.machines[0].events.MultiplayerPostPlayerDisconnected.Fire(2);
	check(h.pingEnabled and h.refreshes > refreshes, "disconnect refreshes option availability");
	options.pings = true;
	l.machines[0].events.GameConfigChanged.Fire();
	players[3].absent = false;
	l.machines[0].events.MultiplayerPlayerConnected.Fire(2);
	check(l.actif() == "0" and h.pingEnabled and not h.departEnabled,
		"incompatible arrival: selected pings may be disabled, other POL cannot be enabled");
	options.pings = false;
	l.machines[0].events.GameConfigChanged.Fire();
	check(l.actif() == "1" and not h.pingEnabled and h.departEnabled,
		"unchecking pings restores other POL immediately without a player-info event");
	check(not l.machines[1].env.pingEnabled and not l.machines[1].env.uiEnabled,
		"clients retain host-only setup restrictions");
	Lancer(l);
	local pol, refreshes = l.machines[0].pol, h.refreshes;
	players[2].absent = true;
	l.machines[0].events.MultiplayerPostPlayerDisconnected.Fire(1);
	l.machines[0].events.GameConfigChanged.Fire();
	check(l.machines[0].pol == pol and h.refreshes == refreshes,
		"in-game config/disconnect events do not renegotiate POL or rebuild lobby controls");
end

-- Launch window: after the countdown the lobby is hidden but still open until the load screen, and
-- the launch data already carry the verdict. A player without BGE who leaves then must not turn the
-- host's verdict (and POL) on for the host alone.
do
	local players = { { nom = "Hôte" }, { nom = "Bob", proxy = false } };
	local l = NewLobby(players);
	l.open();
	check(l.actif() == "0", "launch window: verdict 0 with Bob without BGE");
	l.countdown();
	local h = l.machines[0];
	local verdict, pol = l.verdict(), h.pol;
	h.cache = true;
	players[2].absent = true;
	h.events.MultiplayerPostPlayerDisconnected.Fire(1);
	h.events.GameConfigChanged.Fire();
	check(l.verdict() == verdict and h.pol == pol,
		"launch window: disconnect/config events leave the verdict and POL as launched");
	-- The same events in a visible lobby do recompute it.
	h.cache = false;
	h.events.MultiplayerPostPlayerDisconnected.Fire(1);
	check(l.actif() == "1", "visible lobby: disconnect recomputes the verdict");
end

-- Identité dans l'annonce (rapport BGE-141E15). Un swap n'échange que le nom réseau et l'état
-- « prêt » : l'emplacement garde l'annonce de son ancien occupant. On la recopie ici sur
-- l'emplacement d'un joueur sans BetterGameExperience, sur chaque machine, comme après le swap.
local function Noms(...)
	local valeurs = {};
	for i, nom in ipairs({ ... }) do valeurs[i - 1] = { NETWORK_NAME = nom }; end
	return valeurs;
end
local function Heriter(l, de, vers)
	local source = l.machines[de].values[de];
	for _, m in pairs(l.machines) do
		m.values[vers].BGD_VERSION = source.BGD_VERSION;
		m.values[vers].BGD_MEDIAS = source.BGD_MEDIAS;
	end
	l.machines[l.host].events.PlayerInfoChanged.Fire(vers);
end

-- Identités en place : verdict 1 comme avant, l'annonce porte l'identifiant Steam du joueur.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Zoé" } },
		{ valeurs = Noms("Hote@76561198000000100", "Bob@76561198000000111", "Zoe@76561198000000222") });
	l.open();
	check(l.actif() == "1", "identités : verdict 1 (" .. tostring(l.verdict()) .. ")");
	check(l.machines[1].values[1].BGD_VERSION:find("~76561198000000111$") ~= nil,
		"identité dans l'annonce : " .. tostring(l.machines[1].values[1].BGD_VERSION));
	l.countdown();
	for id = 0, 2 do check(Pol(l, id) == "actifs", "identités : machine " .. id .. " POL actifs"); end
end

-- Le cas du rapport : StulioS, sans BetterGameExperience, prend l'emplacement qui porte l'annonce
-- de Mateo. Elle n'a pas son identité : verdict 0, StulioS nommé.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Mateo" }, { nom = "StulioS", proxy = false } },
		{ valeurs = Noms("Ldk@76561198201452549", "Mateo@76561198080123253", "StulioS@76561198120607640") });
	l.open();
	check(l.actif() == "0", "avant le swap : verdict 0");
	Heriter(l, 1, 2);
	check(l.actif() == "0", "annonce héritée d'un autre joueur : verdict 0 (" .. tostring(l.verdict()) .. ")");
	l.countdown();
	check(LastChat(l):find("StulioS", 1, true) ~= nil and LastChat(l):find("COLOR_RED", 1, true) ~= nil,
		"StulioS nommé en rouge : " .. LastChat(l));
	check(Pol(l, 0) == "désactivés" and Pol(l, 1) == "désactivés", "POL désactivés chez l'hôte et Mateo");
end

-- Complément, sans identité (réseau local) : un jeton personnel sur deux emplacements ne compte pour
-- aucun.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Mateo" }, { nom = "StulioS", proxy = false } });
	l.open();
	Heriter(l, 1, 2);
	check(l.actif() == "0", "jeton personnel en double : verdict 0 (" .. tostring(l.verdict()) .. ")");
end

-- En partie : un remplaçant sans BetterGameExperience sur l'emplacement d'un joueur parti hérite de
-- son annonce ; l'hôte ne relaie pas son jeton et l'avertit.
do
	local joueurs = { { nom = "Hôte" }, { nom = "Bob" }, { nom = "Sub", proxy = false, absent = true } };
	local l = NewLobby(joueurs, { valeurs = Noms("Hote@100", "Bob@111", "Sub@333") });
	l.open();
	l.countdown();
	check(Pol(l, 0) == "actifs", "remplaçant : POL actifs au lancement");
	Lancer(l);
	joueurs[3].absent, joueurs[3].pret = false, true;
	local avant = l.verdict();
	Heriter(l, 1, 2);
	check(l.verdict() == avant, "remplaçant : verdict inchangé");
	check(LastChat(l):find("Sub", 1, true) ~= nil and LastChat(l):find("COLOR_RED", 1, true) ~= nil,
		"remplaçant averti en rouge : " .. LastChat(l));
end

-- Drop protection of a machine: the state passed to the proxy (Civ6Proxy_FixerDeparts).
local function Departs(lobby, id)
	return lobby.machines[id].departs == true;
end

local function VerdictDeparts(lobby)
	return lobby.machines[lobby.host].values[lobby.host].BGD_VERDICT_DEPARTS;
end

-- Drop protection 1. Other versions, same level: POL off, drop protection on everywhere. Same
-- version: both on.
do
	local l = NewLobby({ { nom = "Hôte", version = "0.2.0" }, { nom = "Bob", version = "0.3.0" }, { nom = "Zoé", version = "0.2.0" } });
	l.open();
	check(l.actif() == "0", "mixed versions: POL verdict 0");
	check(tostring(VerdictDeparts(l)):match("^1@[^:]+:1$") ~= nil, "mixed versions, same level: drop verdict on (" .. tostring(VerdictDeparts(l)) .. ")");
	l.countdown();
	for id = 0, 2 do
		check(Pol(l, id) == "désactivés", "mixed versions, machine " .. id .. ": POL off");
		check(Departs(l, id), "mixed versions, machine " .. id .. ": drop protection on");
	end
	local s = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } });
	s.open();
	s.countdown();
	check(Pol(s, 0) == "actifs" and Pol(s, 1) == "actifs" and Departs(s, 0) and Departs(s, 1), "same version: POL and drop protection on");
end

-- Drop protection 2. Off for everyone with a player of a version without it (0.15.0 or older),
-- without BGE, of another level, or whose BGE cannot announce itself.
do
	for _, cas in ipairs({
		{ quoi = "version without the level", j = { nom = "Bob", version = "0.1.5", niveau = false } },
		{ quoi = "without BGE", j = { nom = "Bob", proxy = false } },
		{ quoi = "other level", j = { nom = "Bob", version = "0.3.0", niveau = 2 } },
		{ quoi = "BGE unavailable", j = { nom = "Bob", indispo = "actif=off" } },
	}) do
		local l = NewLobby({ { nom = "Hôte", version = "0.2.0" }, cas.j, { nom = "Zoé", version = "0.4.0" } });
		l.open();
		l.countdown();
		check(tostring(VerdictDeparts(l)):match(":0$") ~= nil, cas.quoi .. ": drop verdict off (" .. tostring(VerdictDeparts(l)) .. ")");
		for id = 0, 2 do
			check(not Departs(l, id), cas.quoi .. ", machine " .. id .. ": drop protection off");
		end
	end
	-- A player who arrives later without the level turns the verdict off.
	local joueurs = { { nom = "Hôte", version = "0.2.0" }, { nom = "Bob", version = "0.3.0" }, { nom = "Léo", version = "0.1.5", niveau = false, absent = true } };
	local l = NewLobby(joueurs);
	l.open();
	check(Departs(l, 0) and Departs(l, 1), "before Léo arrives: on");
	joueurs[3].absent = false;
	l.machines[0].events.MultiplayerPlayerConnected.Fire(2);
	check(not Departs(l, 0) and not Departs(l, 1), "after Léo arrives: off");
end

-- Drop protection 3. A level that does not count: left on a seat by a saved game, written with
-- another personal token, or of a player the host does not list.
do
	local l = NewLobby({ { nom = "Hôte", version = "0.2.0" }, { nom = "Bob", proxy = false } },
		{ valeurs = { [1] = { BGD_VERSION = "0.3.0@ancien#vieux", BGD_DEPARTS = "1#vieux" } } });
	l.open();
	check(tostring(VerdictDeparts(l)):match(":0$") ~= nil, "level from a saved game: off");

	local m = NewLobby({ { nom = "Hôte", version = "0.2.0" }, { nom = "Zoé", version = "0.3.0" } });
	m.open();
	local h = m.machines[0];
	h.values[1].BGD_DEPARTS = "1#autre";
	h.events.PlayerInfoChanged.Fire(1);
	check(tostring(VerdictDeparts(m)):match(":0$") ~= nil, "level with another personal token: off");

	local n = NewLobby({ { nom = "Hôte", version = "0.2.0" }, { nom = "Zoé", version = "0.3.0" } });
	n.open();
	local z = n.machines[1];
	check(Departs(n, 1), "Zoé listed by the host: on");
	local liste = z.values[0].BGD_VERDICT;
	local perso = z.values[1].BGD_VERSION:match("#(.*)$");
	local i, j = liste:find(perso, 1, true);
	z.values[0].BGD_VERDICT = liste:sub(1, i - 1) .. "autre" .. liste:sub(j + 1);
	z.events.PlayerInfoChanged.Fire(0);
	check(not Departs(n, 1), "Zoé missing from the host's list: off");
end

-- Drop protection 4. In game, protection on and POL off: a player of another version who comes back
-- gets their token relayed, and turns the protection on again; POL stays off, nobody is warned.
do
	local l = NewLobby({ { nom = "Hôte", version = "0.2.0" }, { nom = "Bob", version = "0.3.0" }, { nom = "Zoé", version = "0.2.0" } });
	l.open();
	l.countdown();
	local lignes = #l.chat;
	Lancer(l);
	local bob = l.machines[1];
	bob.cache = false;
	bob.luaEvents.JoiningRoom_ShowStagingRoom.Fire();
	check(Departs(l, 1), "Bob back: drop protection on");
	check(Pol(l, 1) == "désactivés", "Bob back: POL off");
	local perso = bob.values[1].BGD_VERSION:match("#(.*)$");
	check(l.verdict():find(perso, 1, true) ~= nil, "Bob's token relayed by the host");
	check(#l.chat == lignes, "no warning");
end

-- Drop protection 5. Host migration in game, protection on and POL off: the new host writes its drop
-- verdict, and a player who joins afterwards turns the protection on.
do
	local l = NewLobby({ { nom = "Hôte", version = "0.2.0" }, { nom = "Bob", version = "0.3.0" }, { nom = "Zoé", version = "0.2.0" } });
	l.open();
	l.countdown();
	Lancer(l);
	local bob = l.machines[1];
	bob.env.Civ6Proxy_PolActifs = function() return bob.pol and 1 or 0; end
	assert(load(PARTIE, "=partie.lua", "t", bob.env))();
	l.host = 1;
	for _, m in pairs(l.machines) do m.events.MultiplayerHostMigrated.Fire(1); end
	local jh = bob.values[1].BGD_VERSION:match("@(.-)#");
	check(bob.values[1].BGD_VERDICT_DEPARTS == "1@" .. jh .. ":1", "new host: drop verdict taken over (" .. tostring(bob.values[1].BGD_VERDICT_DEPARTS) .. ")");
	local z = l.machines[2];
	z.cache = false;
	z.luaEvents.JoiningRoom_ShowStagingRoom.Fire();
	check(Departs(l, 2), "Zoé joining after the migration: on");
	check(Pol(l, 2) == "désactivés", "Zoé joining after the migration: POL off");
	-- Protection off at launch: taken over as off.
	local o = NewLobby({ { nom = "Hôte", version = "0.2.0" }, { nom = "Bob", version = "0.3.0" }, { nom = "Léo", proxy = false } });
	o.open();
	o.countdown();
	Lancer(o);
	local b = o.machines[1];
	b.env.Civ6Proxy_PolActifs = function() return b.pol and 1 or 0; end
	assert(load(PARTIE, "=partie.lua", "t", b.env))();
	o.host = 1;
	b.events.MultiplayerHostMigrated.Fire(1);
	check(tostring(b.values[1].BGD_VERDICT_DEPARTS):match(":0$") ~= nil and not Departs(o, 1), "protection off at launch: taken over as off");
end

-- Drop protection 6. The host's last drop verdict reaches a client after its lobby was hidden, or
-- during the load: turned on, the same as everyone else; never off, and not for another level.
do
	local l = NewLobby({ { nom = "Hôte", version = "0.2.0" }, { nom = "Bob", version = "0.3.0" } });
	l.open();
	local b = l.machines[1];
	local final = b.values[0].BGD_VERDICT_DEPARTS;
	b.values[0].BGD_VERDICT_DEPARTS = final:gsub(":1$", ":0");
	b.events.PlayerInfoChanged.Fire(0);
	l.countdown();
	check(not Departs(l, 1), "drop verdict off at the countdown: off");
	b.cache = true;
	b.values[0].BGD_VERDICT_DEPARTS = final;
	b.events.PlayerInfoChanged.Fire(0);
	check(Departs(l, 1), "drop verdict arriving while the lobby is hidden: on");
	b.values[0].BGD_VERDICT_DEPARTS = final:gsub(":1$", ":0");
	b.events.PlayerInfoChanged.Fire(0);
	check(Departs(l, 1), "hidden lobby: never turned off");
	local function Charger(m)
		local ev = NewEvent();
		local env = setmetatable({
			Events = { LoadScreenContentReady = ev, LoadScreenClose = NewEvent() },
			GameConfiguration = {
				IsNetworkMultiplayer = function() return true; end,
				IsHotseat = function() return false; end,
				IsPlayByCloud = function() return false; end,
			},
			Network = { GetLocalPlayerID = function() return m.id; end, GetGameHostPlayerID = function() return l.host; end },
			PlayerConfigurations = setmetatable({}, { __index = function(_, pid)
				local v = m.values[pid];
				return v and { GetValue = function(_, k) return v[k]; end };
			end }),
			Civ6Proxy_FixerPol = function(a) m.pol = (a == 1); end,
			Civ6Proxy_FixerDeparts = function(a) m.departs = (a == 1); end,
			Civ6Proxy_NiveauDeparts = function() return m.niveau or 1; end,
			Civ6Proxy_Journal = function(t) m.log = (m.log or "") .. t .. "\n"; end,
		}, { __index = _G });
		assert(load(CHARGEMENT, "=chargement.lua", "t", env))();
		ev.Fire();
	end
	b.departs = false;
	b.values[0].BGD_VERDICT_DEPARTS = final;
	Charger(b);
	check(Departs(l, 1) and b.pol ~= true, "at load: drop protection on, POL off");
	check(b.log:find("load: drop protection on (launch data)", 1, true) ~= nil, "decision at load logged");
	b.departs, b.niveau = false, 2;
	Charger(b);
	check(not Departs(l, 1), "at load, another level: stays off");
	b.niveau = nil;
	b.values[0].BGD_VERDICT_DEPARTS = final:gsub(":1$", ":0");
	Charger(b);
	check(not Departs(l, 1), "at load, drop verdict off: stays off");
	l.machines[0].departs = false;
	Charger(l.machines[0]);
	check(Departs(l, 0), "host at load: on (its own drop verdict)");
end

-- Sync level 1. In game, on for each client of a host of the same level, whatever the BGE versions; the
-- lobby and the host turn nothing on.
local function EnPartie(lobby, id)
	local m = lobby.machines[id];
	m.env.Civ6Proxy_PolActifs = m.env.Civ6Proxy_PolActifs or function() return m.pol and 1 or 0; end
	m.synchro = nil;
	assert(load(PARTIE, "=partie.lua", "t", m.env))();
	return m.synchro;
end
local function Lancee(joueurs, options)
	local l = NewLobby(joueurs, options);
	l.open();
	l.countdown();
	Lancer(l);
	return l;
end
do
	local l = NewLobby({ { nom = "Hôte", version = "0.2.0" }, { nom = "Bob", version = "0.3.0" }, { nom = "Zoé" }, { nom = "IA", ia = true, proxy = false } });
	l.open();
	check(tostring(l.machines[1].values[0].BGD_SYNCHRO):match("^1#.+$") ~= nil, "sync level announced by the host");
	check(l.machines[1].values[0].BGD_SYNCHRO_COMPACTE == "1#" .. tostring(l.machines[1].values[0].BGD_VERSION):match("#(.*)$"),
		"compact protocol announced with the token of the announcement");
	for id = 0, 2 do
		check(l.machines[id].synchro == -1, "lobby, machine " .. id .. ": off");
	end
	l.countdown();
	Lancer(l);
	check(EnPartie(l, 0) == -1, "the host turns nothing on");
	check(EnPartie(l, 1) == 0 and EnPartie(l, 2) == 0, "same level, other versions: on (the AI does not count)");
	l.machines[1].synchro = nil;
	l.machines[1].events.LoadScreenClose.Fire();
	check(l.machines[1].synchro == 0, "end of load: on");
end

-- Sync level 2. Off with a host without BGE, of a version without the level, of another level, or
-- without it installed; off on such a client's own machine only.
do
	for _, sans in ipairs({
		{ nom = "Léo", proxy = false }, { nom = "Léo", synchro = false }, { nom = "Léo", synchro = 2 },
		{ nom = "Léo", synchro = "off" }, { nom = "Léo", indispo = "actif=off" },
		{ nom = "Léo", proxy = false, ia = true, observer = true },
	}) do
		local quoi = tostring(sans.proxy) .. "/" .. tostring(sans.synchro) .. "/" .. tostring(sans.indispo);
		local l = Lancee({ { nom = "Hôte" }, { nom = "Bob" }, sans });
		check(EnPartie(l, 1) == 0, "another client without it: on (" .. quoi .. ")");
		if sans.proxy ~= false and sans.synchro ~= false and not sans.indispo then
			check(EnPartie(l, 2) == -1, "client without it: off on its own machine (" .. quoi .. ")");
		end
		if not sans.observer then
			local o = Lancee({ sans, { nom = "Bob" }, { nom = "Zoé" } });
			check(EnPartie(o, 1) == -1 and EnPartie(o, 2) == -1, "host without it: off (" .. quoi .. ")");
		end
	end
	local v = Lancee({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Léo", synchro = false } });
	EnPartie(v, 2);
	check(v.machines[2].synchro == nil, "version without it: nothing set");
	local o = Lancee({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Obs", observer = true } }, { pings = true });
	check(EnPartie(o, 1) == 0, "observer with it: on");
end

-- Sync level 3. A player without it who joins or leaves in game changes nothing; a change of the host
-- that no event tells is seen at the next turn.
do
	local joueurs = { { nom = "Hôte" }, { nom = "Bob" }, { nom = "Léo", proxy = false, absent = true } };
	local l = Lancee(joueurs);
	local bob = l.machines[1];
	check(EnPartie(l, 1) == 0, "without Léo: on");
	joueurs[3].absent = false;
	bob.events.MultiplayerPlayerConnected.Fire(2);
	check(bob.synchro == 0, "Léo joins: still on");
	joueurs[3].absent = true;
	bob.events.MultiplayerPostPlayerDisconnected.Fire(2);
	check(bob.synchro == 0, "Léo leaves: still on");
	bob.values[0].BGD_SYNCHRO = nil;
	bob.events.TurnBegin.Fire(5);
	check(bob.synchro == -1, "host's level gone: off at the next turn");
end

-- Sync level 4. An empty level is written once: the game reads back an empty string as nil.
do
	local l = NewLobby({ { nom = "Hôte", synchro = "off" }, { nom = "Bob", synchro = "off" } });
	l.open();
	local avant = l.machines[0].envois;
	l.machines[0].events.PlayerInfoChanged.Fire(0);
	l.machines[0].events.PlayerInfoChanged.Fire(1);
	check(l.machines[0].envois == avant, "empty level: not published again (" .. avant .. ", " .. l.machines[0].envois .. ")");
end

-- Sync level 5. Values that do not count: of a saved game, with another personal token, of a host
-- that does not list this client, of another game.
do
	local function Cas(quoi, change, attendu)
		local l = Lancee({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Zoé" } });
		local v = l.machines[1].values;
		change(v[0], v[1], v[2]);
		check(EnPartie(l, 1) == attendu, quoi .. ": " .. tostring(l.machines[1].synchro));
	end
	Cas("untouched", function() end, 0);
	Cas("host's level with another token", function(h) h.BGD_SYNCHRO = "1#autre"; end, -1);
	Cas("another client's level with another token", function(_, _, z) z.BGD_SYNCHRO = "1#autre"; end, 0);
	Cas("another client's announcement of another game", function(_, _, z) z.BGD_VERSION = z.BGD_VERSION:gsub("@[^#]*#", "@autre#"); end, 0);
	Cas("our announcement of another game", function(_, c) c.BGD_VERSION = c.BGD_VERSION:gsub("@[^#]*#", "@autre#"); end, -1);
	Cas("host without an announcement", function(h) h.BGD_VERSION = nil; end, -1);
	Cas("verdict of another game", function(h) h.BGD_VERDICT = h.BGD_VERDICT:gsub("@[^:]+:", "@autre:"); end, -1);
	Cas("not listed by the host", function(h) h.BGD_VERDICT = h.BGD_VERDICT:gsub(":([01]):.*$", ":%1:autre"); end, -1);
	Cas("client without an announcement", function(_, c) c.BGD_VERSION = nil; end, -1);
	Cas("no verdict", function(h) h.BGD_VERDICT = nil; end, -1);
	Cas("level with text", function(h) h.BGD_SYNCHRO = "x" .. h.BGD_SYNCHRO; end, -1);
	-- A seat that kept the announcement of the player who left it, now played by someone without BGE.
	Cas("announcement left on the host's seat", function(h) h.NETWORK_NAME = "Léo@76561"; end, -1);
	Cas("announcement left on another seat", function(_, _, z) z.NETWORK_NAME = "Léo@76561"; end, 0);
	-- Everything the host wrote in an earlier game, now played by someone without BGE.
	local l = Lancee({ { nom = "Hôte", proxy = false }, { nom = "Bob" } },
		{ valeurs = { [0] = { BGD_VERSION = "0.1.0@ancien#vieux", BGD_SYNCHRO = "1#vieux", BGD_VERDICT = "0.1.0@ancien:1:vieux,vieux2" } } });
	check(EnPartie(l, 1) == -1, "values of a saved game: " .. tostring(l.machines[1].synchro));
end

-- Sync level 6. Host migration: off until the new host has taken the verdict over, then on; the client
-- that becomes the host turns it off.
do
	local joueurs = { { nom = "Hôte" }, { nom = "Bob" }, { nom = "Zoé" } };
	local l = Lancee(joueurs);
	check(EnPartie(l, 1) == 0 and EnPartie(l, 2) == 0, "both on with the first host");
	l.host = 1;
	joueurs[1].absent = true;
	local z = l.machines[2];
	z.events.MultiplayerHostMigrated.Fire(1);
	check(z.synchro == -1, "new host, verdict not taken over yet: " .. tostring(z.synchro));
	l.machines[1].events.MultiplayerHostMigrated.Fire(1);
	check(z.synchro == 1, "verdict taken over: on with the new host (" .. tostring(z.synchro) .. ")");
	check(l.machines[1].synchro == -1, "the new host: off");
end
-- The compact sync protocol is announced apart from the version: a machine whose hooks are not in,
-- or a build of the same version without them, announces none and keeps the POL fixes.
do
	local l = Lancee({ { nom = "Hôte" }, { nom = "Bob", compacte = 0 }, { nom = "Zoé", compacte = false } });
	for id = 0, 2 do
		check(l.machines[id].pol == true, "compact protocol, machine " .. id .. ": POL on");
	end
	check(tostring(l.machines[0].values[0].BGD_SYNCHRO_COMPACTE):match("^1#.+$") ~= nil, "host: protocol announced");
	check(l.machines[0].values[1].BGD_SYNCHRO_COMPACTE == nil, "hooks not in: no protocol");
	check(l.machines[0].values[2].BGD_SYNCHRO_COMPACTE == nil, "build without it: no protocol");
end

-- POL bits of a machine as the GameCore proxy reads them (BgdPolBits): none without POL.
local function Bits(lobby, id)
	local m = lobby.machines[id];
	return (m.pol == true) and (m.polBits or 0) or 0;
end

local function VerdictBits(lobby)
	return lobby.machines[lobby.host].values[lobby.host].BGD_VERDICT_POL_BITS;
end

local function JetonHote(lobby)
	return lobby.machines[lobby.host].values[lobby.host].BGD_VERSION:match("@(.-)#");
end

-- The in-game relay on machine `id`, which becomes host.
local function Migrer(l, id)
	local m = l.machines[id];
	m.env.Civ6Proxy_PolActifs = function() return m.pol and 1 or 0; end
	assert(load(PARTIE, "=partie.lua", "t", m.env))();
	l.host = id;
	m.events.MultiplayerHostMigrated.Fire(id);
	return m;
end

-- POL bits 1. Only PCs: the host's bits verdict has every bit, each machine announces its bits with
-- its token, and keeps them through the countdown.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Zoé" } });
	l.open();
	check(VerdictBits(l) == "31@" .. JetonHote(l), "PCs only: bits verdict 31 (" .. tostring(VerdictBits(l)) .. ")");
	for id = 0, 2 do
		local perso = l.machines[id].values[id].BGD_VERSION:match("#(.*)$");
		check(l.machines[id].values[id].BGD_POL_BITS == "31#" .. perso, "machine " .. id .. ": announces its bits with its token");
	end
	l.countdown();
	for id = 0, 2 do check(Bits(l, id) == 31, "PCs only: machine " .. id .. " bits 31"); end
	check(l.machines[0].log:find("POL bits verdict 31@" .. JetonHote(l), 1, true) ~= nil, "host: verdict logged");
end

-- POL bits 2. A Mac client: POL on for everyone, no bit for anyone.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Mac", bits = false }, { nom = "Zoé" } });
	l.open();
	check(l.actif() == "1", "Mac client: POL verdict 1");
	check(VerdictBits(l) == "0@" .. JetonHote(l), "Mac client: bits verdict 0 (" .. tostring(VerdictBits(l)) .. ")");
	check(l.machines[1].values[1].BGD_POL_BITS == nil, "the Mac announces no bits");
	l.countdown();
	for id = 0, 2 do
		check(Pol(l, id) == "actifs", "Mac client: machine " .. id .. " POL on");
		check(Bits(l, id) == 0, "Mac client: machine " .. id .. " no bit");
	end
end

-- POL bits 3. A Mac host: it writes a bits verdict 0, the PCs have none.
do
	local l = NewLobby({ { nom = "Mac", bits = false }, { nom = "Bob" }, { nom = "Zoé" } });
	l.open();
	check(l.actif() == "1", "Mac host: POL verdict 1");
	check(VerdictBits(l) == "0@" .. JetonHote(l), "Mac host: bits verdict 0 (" .. tostring(VerdictBits(l)) .. ")");
	l.countdown();
	for id = 1, 2 do check(Pol(l, id) == "actifs" and Bits(l, id) == 0, "Mac host: PC " .. id .. " POL on, no bit"); end
end

-- POL bits 4. Ports with some of the fixes: the verdict keeps the bits every human has.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Port A", bits = 5 }, { nom = "Zoé" } });
	l.open();
	check(VerdictBits(l) == "5@" .. JetonHote(l), "port with bits 5: verdict 5 (" .. tostring(VerdictBits(l)) .. ")");
	l.countdown();
	for id = 0, 2 do check(Bits(l, id) == 5, "port with bits 5: machine " .. id .. " bits 5"); end
	local o = NewLobby({ { nom = "Port A", bits = 5 }, { nom = "Port B", bits = 6 }, { nom = "Zoé" } });
	o.open();
	check(VerdictBits(o) == "4@" .. JetonHote(o), "bits 5 and 6: verdict 4 (" .. tostring(VerdictBits(o)) .. ")");
	o.countdown();
	for id = 0, 2 do check(Bits(o, id) == 4, "bits 5 and 6: machine " .. id .. " bits 4"); end
end

-- POL bits 5. POL off (a player without the proxy): no bit, whatever the bits verdict.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob", proxy = false }, { nom = "Zoé" } });
	l.open();
	l.countdown();
	for id = 0, 2, 2 do check(Bits(l, id) == 0, "POL off: machine " .. id .. " no bit"); end
end

-- POL bits 6. Values of a previous session: a Mac's slot still holds a PC's bits announcement, and a
-- client's slot holds host verdicts (a swap with the host leaves them). Each client clears them.
do
	local vieux = { BGD_POL_BITS = "31#vieux~1", BGD_VERDICT = "0.1.0@vieux:1:", BGD_VERDICT_DEPARTS = "1@vieux:1", BGD_VERDICT_POL_BITS = "31@vieux" };
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Mac", bits = false }, { nom = "Bob" } },
		{ valeurs = { [1] = vieux, [2] = { BGD_VERDICT = "0.1.0@vieux:1:", BGD_VERDICT_POL_BITS = "31@vieux" } } });
	l.open();
	check(l.machines[1].values[1].BGD_POL_BITS == "", "saved bits announcement cleared by the Mac");
	check(VerdictBits(l) == "0@" .. JetonHote(l), "saved announcement: bits verdict 0");
	for id = 1, 2 do
		for _, cle in ipairs({ "BGD_VERDICT", "BGD_VERDICT_DEPARTS", "BGD_VERDICT_POL_BITS" }) do
			local v = l.machines[0].values[id][cle];
			check(v == nil or v == "", "client " .. id .. ": " .. cle .. " cleared, the host sees " .. tostring(v));
		end
	end
	check(l.actif() == "1", "cleared verdicts: POL verdict still 1");
end

-- POL bits 7. The host's last bits verdict reaches a client after its lobby was hidden, or during
-- the load. Hidden lobby: raised only. Load screen: set to the host's last verdict, up or down.
-- Local games: every bit of the port.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" } });
	l.open();
	local b = l.machines[1];
	local final = b.values[0].BGD_VERDICT_POL_BITS;
	b.values[0].BGD_VERDICT_POL_BITS = final:gsub("^%d+", "0");
	b.events.PlayerInfoChanged.Fire(0);
	l.countdown();
	check(Bits(l, 1) == 0, "bits verdict 0 at the countdown: no bit");
	b.cache = true;
	b.values[0].BGD_VERDICT_POL_BITS = final;
	b.events.PlayerInfoChanged.Fire(0);
	check(Bits(l, 1) == 31, "bits verdict arriving while the lobby is hidden: 31");
	local function Charger(m, reseau, natives)
		local ev = NewEvent();
		local env = setmetatable({
			Events = { LoadScreenContentReady = ev, LoadScreenClose = NewEvent() },
			GameConfiguration = {
				IsNetworkMultiplayer = function() return reseau ~= false; end,
				IsHotseat = function() return false; end,
				IsPlayByCloud = function() return false; end,
			},
			Network = { GetLocalPlayerID = function() return m.id; end, GetGameHostPlayerID = function() return l.host; end },
			PlayerConfigurations = setmetatable({}, { __index = function(_, pid)
				local v = m.values[pid];
				return v and { GetValue = function(_, k) return v[k]; end };
			end }),
			Civ6Proxy_FixerPol = function(a) m.pol = (a == 1); end,
			Civ6Proxy_Journal = function(t) m.log = (m.log or "") .. t .. "\n"; end,
		}, { __index = _G });
		if natives ~= false then
			env.Civ6Proxy_PolBits = function() return 31; end
			env.Civ6Proxy_FixerPolBits = function(a) m.polBits = EtBits(math.tointeger(a) or 0, 31); end
		end
		assert(load(CHARGEMENT, "=chargement.lua", "t", env))();
		ev.Fire();
	end
	b.polBits = 0;
	Charger(b);
	check(Bits(l, 1) == 31, "at load: bits 31 (launch data)");
	check(b.log:find("load: POL bits 31 (launch data)", 1, true) ~= nil, "decision at load logged");
	-- A player connected during the launch: the host lowered its verdict after the countdown.
	b.values[0].BGD_VERDICT_POL_BITS = final:gsub("^%d+", "4");
	Charger(b);
	check(Bits(l, 1) == 4, "at load, bits verdict lowered after the countdown: lowered (" .. tostring(Bits(l, 1)) .. ")");
	check(b.log:find("load: POL bits 4 (launch data)", 1, true) ~= nil, "lowered bits logged");
	b.values[0].BGD_VERDICT_POL_BITS = "0@autre";
	Charger(b);
	check(Bits(l, 1) == 4, "at load, bits verdict of another lobby: unchanged");
	b.values[0].BGD_VERDICT_POL_BITS = final;
	b.pol = false;
	Charger(b, true, false);
	check(b.pol == true and Bits(l, 1) == 4, "at load, a Mac (no native): POL on, no error");
	b.pol, b.polBits = false, 0;
	Charger(b, false);
	check(Bits(l, 1) == 31, "local game: every bit of the port");
end

-- POL bits 8. Host migration in game: the new host takes its bits verdict over from its own state,
-- and a player joining after it gets them. A Mac that becomes host writes 0.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Zoé" } });
	l.open();
	l.countdown();
	Lancer(l);
	local bob = Migrer(l, 1);
	local jh = bob.values[1].BGD_VERSION:match("@(.-)#");
	check(bob.values[1].BGD_VERDICT_POL_BITS == "31@" .. jh, "new host: bits verdict taken over (" .. tostring(bob.values[1].BGD_VERDICT_POL_BITS) .. ")");
	local z = l.machines[2];
	z.cache = false;
	z.polBits = 0;
	z.luaEvents.JoiningRoom_ShowStagingRoom.Fire();
	check(Bits(l, 2) == 31, "player joining after the migration: bits 31");
	-- A Mac in the game: no bit at launch, taken over as 0; the Mac as host writes 0 too.
	local o = NewLobby({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Mac", bits = false } });
	o.open();
	o.countdown();
	Lancer(o);
	local b = Migrer(o, 1);
	check(tostring(b.values[1].BGD_VERDICT_POL_BITS):find("^0@") ~= nil and Bits(o, 1) == 0, "Mac in the game: taken over as 0");
	local mac = Migrer(o, 2);
	check(mac.values[2].BGD_VERDICT_POL_BITS == "0@" .. mac.values[2].BGD_VERSION:match("@(.-)#"), "Mac new host: bits verdict 0 (" .. tostring(mac.values[2].BGD_VERDICT_POL_BITS) .. ")");
	check(mac.values[2].BGD_VERDICT ~= nil, "Mac new host: POL verdict taken over");
end

-- POL bits 9. A bits verdict in a slot that disagrees with the game (left from another host, or
-- from an older version that did not clear it): the new host writes its own bits again, once.
do
	local l = NewLobby({ { nom = "Hôte" }, { nom = "Bob" }, { nom = "Mac", bits = false } });
	l.open();
	l.countdown();
	Lancer(l);
	local bob = l.machines[1];
	local jh = bob.values[1].BGD_VERSION:match("@(.-)#");
	bob.values[1].BGD_VERDICT = "0.1.0@" .. jh .. ":1:";
	bob.values[1].BGD_VERDICT_POL_BITS = "31@" .. jh;
	Migrer(l, 1);
	check(bob.values[1].BGD_VERDICT_POL_BITS == "0@" .. jh, "stale bits verdict 31 written again as 0 (" .. tostring(bob.values[1].BGD_VERDICT_POL_BITS) .. ")");
	local _, n = (bob.log or ""):gsub("POL bits verdict written from our own state", "");
	check(n == 1, "written once and logged once (" .. n .. ")");
	bob.events.PlayerInfoChanged.Fire(0);
	local _, n2 = (bob.log or ""):gsub("POL bits verdict written from our own state", "");
	check(n2 == 1, "no new line while it agrees");
	check(not (bob.log or ""):find("taken over as the new host", 1, true), "the POL verdict was not taken over");
	-- The old host comes back: no bit, like everyone.
	local h = l.machines[0];
	h.cache = false;
	h.polBits = 0;
	h.luaEvents.JoiningRoom_ShowStagingRoom.Fire();
	check(Bits(l, 0) == 0, "old host back: no bit, like the others");
end

-- POL bits 10. In game, a port with fewer bits (5) joins: once it is ready, the host lowers the bits
-- verdict to 5, sends it and asks once for a reload of everyone that lowers the bits; POL stays on.
-- At that reload every machine takes 5, and the host's new relay leaves the verdict as it is.
do
	local joueurs = { { nom = "Hôte" }, { nom = "Bob" }, { nom = "Port A", bits = 5, absent = true } };
	local l = NewLobby(joueurs);
	l.open();
	l.countdown();
	Lancer(l);
	local n = Recharge(l);
	local hote, port = l.machines[0], l.machines[2];
	local jh = JetonHote(l);
	check(VerdictBits(l) == "31@" .. jh, "bits 10: verdict 31 at launch (" .. tostring(VerdictBits(l)) .. ")");
	joueurs[3].absent = false;
	port.cache = false;
	port.luaEvents.JoiningRoom_ShowStagingRoom.Fire();
	hote.events.PlayerInfoChanged.Fire(2);
	check(VerdictBits(l) == "31@" .. jh and n.baisses == 0, "bits 10: not ready yet: nothing");
	joueurs[3].pret = true;
	hote.events.PlayerInfoChanged.Fire(2);
	check(VerdictBits(l) == "5@" .. jh, "bits 10: verdict lowered to 5 (" .. tostring(VerdictBits(l)) .. ")");
	check(l.machines[1].values[0].BGD_VERDICT_POL_BITS == "5@" .. jh, "bits 10: lowered verdict sent to the others");
	check(l.actif() == "1" and Pol(l, 0) == "actifs", "bits 10: POL stays on");
	check(n.baisses == 1, "bits 10: reload asked once to lower the bits (" .. n.baisses .. ")");
	check(hote.log:find("POL bits verdict lowered to 5@" .. jh .. " for player 2 (5)", 1, true) ~= nil, "bits 10: logged");
	check(Bits(l, 0) == 31 and Bits(l, 2) == 5, "bits 10: until the reload, the host keeps 31 and the port has 5");
	hote.events.PlayerInfoChanged.Fire(1);
	check(n.baisses == 1 and VerdictBits(l) == "5@" .. jh, "bits 10: asked once, the host does not write its own 31 back");
	for id = 0, 2 do
		ChargerPartie(l, l.machines[id]);
		check(Bits(l, id) == 5, "bits 10: machine " .. id .. " bits 5 after the reload (" .. Bits(l, id) .. ")");
	end
	-- The host's game interface is loaded again with the game: a new relay (the old one stays
	-- registered here, which only adds its own check).
	assert(load(PARTIE, "=partie.lua", "t", hote.env))();
	hote.events.PlayerInfoChanged.Fire(2);
	check(n.baisses == 1 and VerdictBits(l) == "5@" .. jh, "bits 10: nothing more after the reload");
	check(not hote.log:find("POL bits verdict written from our own state", 1, true), "bits 10: the verdict agrees with the host after the reload");
end

-- POL bits 11. A Mac without bits joins and the host cannot reload everyone: the verdict stays at
-- 31, logged once (its game will desync, as for a player without BGE). The same with a player of
-- another version connected, whose reload of everyone may not keep its check.
do
	local joueurs = { { nom = "Hôte" }, { nom = "Bob" }, { nom = "Mac", bits = false, absent = true } };
	local l = NewLobby(joueurs);
	l.open();
	l.countdown();
	Lancer(l);
	local n = Recharge(l, false);
	local hote = l.machines[0];
	local jh = JetonHote(l);
	joueurs[3].absent, joueurs[3].pret = false, true;
	l.machines[2].cache = false;
	l.machines[2].luaEvents.JoiningRoom_ShowStagingRoom.Fire();
	hote.events.PlayerInfoChanged.Fire(2);
	hote.events.PlayerInfoChanged.Fire(2);
	check(VerdictBits(l) == "31@" .. jh and n.baisses == 0, "bits 11: verdict left at 31, no reload (" .. tostring(VerdictBits(l)) .. ")");
	local _, lignes = hote.log:gsub("POL bits left at 31 although player 2 %(0%) lack some", "");
	check(lignes == 1, "bits 11: logged once (" .. lignes .. ")");
	check(l.actif() == "1", "bits 11: POL stays on");
	local autres = { { nom = "Hôte", version = "0.2.0" }, { nom = "Bob", version = "0.2.0" },
		{ nom = "Léo", version = "0.1.0", absent = true }, { nom = "Port A", version = "0.2.0", bits = 5, absent = true } };
	local o = NewLobby(autres);
	o.open();
	o.countdown();
	Lancer(o);
	local m = Recharge(o);
	for id = 2, 3 do
		autres[id + 1].absent, autres[id + 1].pret = false, true;
		o.machines[id].cache = false;
		o.machines[id].luaEvents.JoiningRoom_ShowStagingRoom.Fire();
	end
	o.machines[0].events.PlayerInfoChanged.Fire(3);
	check(m.baisses == 0 and VerdictBits(o) == "31@" .. JetonHote(o), "bits 11: no reload while a player of another version is connected ("
		.. m.baisses .. ", " .. tostring(VerdictBits(o)) .. ")");
	check(o.machines[0].log:find("POL bits left at 31 although player 3 (5) lack some", 1, true) ~= nil, "bits 11: logged with another version");
end

if failures > 0 then
	print(failures .. " échec(s)");
	os.exit(1);
end
print("salon.lua : tous les tests passent");
