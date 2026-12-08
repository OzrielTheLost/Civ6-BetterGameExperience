-- ===========================================================================
-- BetterGameDLLs : relais de l'hôte en cours de partie, ajouté à la fin de InGame.lua (ou de son
-- remplaçant du même nom, celui de MPH par exemple) par le proxy de démarrage
-- (startup_proxy/src/salon.rs). Fonctions natives posées par le proxy :
--   Civ6Proxy_PolActifs()     -> 1 si les correctifs POL sont actifs sur cette machine, sinon 0
--   Civ6Proxy_DepartsActifs() -> 1 if the drop protection is on on this machine (salon.lua)
--   Civ6Proxy_NiveauDeparts() -> this proxy's drop protection level
--   Civ6Proxy_NiveauSynchro() -> this proxy's sync level (synchro_commune.rs), nil without one
--   Civ6Proxy_FixerSynchro(joueur) -> the host if it has our sync level, -1 otherwise (see below)
--   Civ6Proxy_Journal(texte)  -> écrit dans RolloverProxy.log
--   Civ6Proxy_GardeMessages() -> reads fixed by the network message guard since the last call
--                                (see below)
--   Civ6Proxy_RelayedPairs()  -> pairs of players relayed through the host, "a-b,c-d"
--   Civ6Proxy_RelinkStart(partner, steamID) -> 1 if the direct link attempt started
--   Civ6Proxy_RelinkState(partner) -> 0 in progress, 1 linked directly, 2 failed
--   Civ6Proxy_RelayForgetPair(a, b) -> removes the pair from the local relay table (see below)
--   Civ6Proxy_RelinkDropTest() -> diagnostic builds: closes the direct link to the `relink_drop`
--                                player once (see below)
--   Civ6Proxy_SyncNotes()     -> major objects repaired for a client at a turn end (host, see below)
--
-- Un joueur qui rejoint la partie en cours, ou s'y reconnecte, passe par le salon : il tire un
-- nouveau jeton et ne croit le verdict de l'hôte que s'il l'y trouve (salon.lua). Or l'hôte est en
-- jeu, son salon ne répond plus. Ce bloc le remplace : chaque fois qu'un humain connecté annonce la
-- version et le jeton de l'hôte, l'hôte ajoute son jeton au verdict de la partie, sans changer
-- l'état des correctifs POL (on ne peut pas les activer ou les couper en pleine partie sans
-- désynchroniser). Le nouveau venu conclut alors comme tout le monde.
-- As in the lobby, the token of a player who announces another version is added too: the drop
-- protection can be on between versions (salon.lua), and a player who comes back must find it on.
-- Their version still keeps POL off on their machine.
-- Only the machine that launched the game has a verdict. A machine that becomes host by migration
-- writes its own: its version, the lobby token of its announcement (the one every player of this
-- game announces), its own POL state, and the tokens of the players present. Without it, nobody
-- joining after a migration would find its token and all would run with POL off. It also writes its
-- drop protection verdict: its level, the same token, its own drop protection state.
-- Si les correctifs POL sont actifs et qu'un humain se met prêt sans s'être annoncé (sans le proxy
-- ou d'une autre version), sa partie se désynchroniserait à chaque tour. Pour un humain sans BGE,
-- l'hôte coupe alors les correctifs POL pour tous, au même point de la simulation sur chaque
-- machine : il met le verdict à 0, et celui de la protection des départs (une machine sans BGE ne
-- l'a pas), le diffuse, et fait recharger tout le monde au prochain contrôle de fin de tour
-- (Civ6Proxy_CouperPol, coupure_pol.rs). Chaque machine équipée coupe les siens à ce chargement
-- (chargement.lua). Il le dit dans le chat. Sans rechargement de tout le monde possible, il prévient
-- seulement : sa partie va se désynchroniser.
-- Pas de coupure tant qu'un humain connecté annonce une autre version de BGE : le rechargement de
-- tout le monde de la 0.15.0 peut oublier la vérification de la partie chargée, que l'hôte
-- attendrait alors jusqu'au départ de ce joueur. L'hôte prévient seulement, comme avant.
-- Un joueur qui revient sans BGE garde dans son emplacement l'annonce d'avant son départ, sous sa
-- propre identité. Avec BGE, il en tire une nouvelle en ouvrant le salon, avant d'être prêt : une
-- annonce encore identique à celle du départ quand il demande la partie de l'hôte ne compte pas.
-- Cette demande (MultiplayerSnapshotRequested) est celle d'une copie après une désynchronisation :
-- l'hôte ne reçoit pas cet événement pour la copie d'une arrivée.
-- Dans l'emplacement d'un joueur parti, « prêt » ne compte pas : il peut être resté de ce joueur, et
-- un joueur équipé qui prend sa place n'a peut-être pas encore annoncé. Seule cette demande compte.
-- Chaque machine note le jeton personnel d'un joueur qui part ; l'hôte le garde aussi dans sa
-- configuration ("BGD_PARTIS" : "id=jeton,id=jeton"), qui passe les chargements et parvient aux
-- joueurs arrivés après le départ. Il l'en retire quand ce joueur, ou un autre à sa place, s'annonce.
--   Civ6Proxy_ReloadAllReady() -> 1 if this machine, as host, can reload everyone
--   Civ6Proxy_CouperPol()      -> 1 if the host reloads everyone at the next turn-end check to turn
--                                 the POL fixes off, 0 if it cannot
-- ===========================================================================

-- avertis : joueurs déjà signalés ; partis : jeton personnel de l'annonce au départ d'un joueur ;
-- demandes : joueurs revenus qui ont demandé la partie ; coupe : verdict coupé, rechargement attendu.
local BGD_PARTIE = { avertis = {}, partis = {}, demandes = {}, coupe = false };

local function BGD_PartieJournal(texte)
	if Civ6Proxy_Journal ~= nil then
		Civ6Proxy_Journal("partie : " .. texte);
	end
end

-- Règle de salon.lua (BGD_AnnonceDe) : l'annonce d'un emplacement ne compte que si elle est de
-- son occupant actuel. Un remplaçant sans le proxy qui prend l'emplacement d'un joueur parti
-- hérite de son annonce : son identité (le jeton personnel "<jeton>~<identité>") la trahit. Sans
-- identité, un jeton personnel présent sur deux emplacements ne compte pour aucun.
local function BGD_PartieIdentite(pc)
	local nom = pc:GetValue("NETWORK_NAME");
	local ident = type(nom) == "string" and string.match(nom, "@(%w+)$") or nil;
	if ident == nil and pc.GetNetworkIdentifer ~= nil then
		local ok, v = pcall(pc.GetNetworkIdentifer, pc);
		ident = ok and v ~= nil and tostring(v) or nil;
	end
	return string.sub(string.gsub(ident or "", "[^%w]", ""), 1, 32);
end
local function BGD_PartieAnnonce(pc)
	return string.match(tostring((pc:GetValue("BGD_VERSION"))), "^([^@#:]*)@([^@#:]*)#([^@#:,]*)$");
end
local function BGD_PartieOccurrences()
	local occurrences = {};
	for _, id in ipairs(GameConfiguration.GetMultiplayerPlayerIDs()) do
		local pc = PlayerConfigurations[id];
		local perso = pc and select(3, BGD_PartieAnnonce(pc));
		if perso ~= nil and perso ~= "" then occurrences[perso] = (occurrences[perso] or 0) + 1; end
	end
	return occurrences;
end
-- Version, host token and personal token of `pc`'s announcement; nil if it was left by another player.
local function BGD_PartieAnnonceDe(pc, occurrences)
	local v, jh, perso = BGD_PartieAnnonce(pc);
	local ident = perso and string.match(perso, "~(%w*)$");
	if (ident ~= nil and ident ~= BGD_PartieIdentite(pc))
		or ((ident == nil or ident == "") and perso ~= nil and (occurrences[perso] or 0) > 1) then
		return nil;  -- annonce restée d'un autre joueur
	end
	return v, jh, perso;
end

-- Le jeton personnel d'un joueur parti : noté ici à son départ, ou par l'hôte (BGD_PARTIS).
local function BGD_PartieDepart(id)
	if BGD_PARTIE.partis[id] ~= nil then return BGD_PARTIE.partis[id]; end
	local ch = PlayerConfigurations[Network.GetGameHostPlayerID()];
	local liste = ch and ch:GetValue("BGD_PARTIS");
	if type(liste) ~= "string" then return nil; end
	for j, perso in string.gmatch(liste, "(%d+)=([^,]+)") do
		if tonumber(j) == id then return perso; end
	end
	return nil;
end

-- Hôte : la liste BGD_PARTIS avec `id` noté parti avec `perso` (nil : retiré). Rend la nouvelle liste,
-- ou nil si rien ne change.
local function BGD_PartieListeDeparts(cfg, id, perso)
	local ancienne = cfg:GetValue("BGD_PARTIS");
	local garde = {};
	for j, p in string.gmatch(type(ancienne) == "string" and ancienne or "", "(%d+)=([^,]+)") do
		if tonumber(j) ~= id then table.insert(garde, j .. "=" .. p); end
	end
	if perso ~= nil and perso ~= "" then table.insert(garde, id .. "=" .. perso); end
	local nouvelle = table.concat(garde, ",");
	if nouvelle == (type(ancienne) == "string" and ancienne or "") then return nil; end
	return nouvelle;
end

local function BGD_PartieRelais()
	if not GameConfiguration.IsNetworkMultiplayer() or GameConfiguration.IsPlayByCloud()
		or not Network.IsGameHost() then
		return;
	end
	local localID = Network.GetLocalPlayerID();
	local cfg = PlayerConfigurations[localID];
	if cfg == nil then return; end
	-- Le verdict de la partie : "<version>@<jeton>:<1|0>:<jetons>", écrit par notre salon.
	local verdict = cfg:GetValue("BGD_VERDICT");
	local version, jeton, actif, liste = string.match(tostring(verdict), "^([^@#:]*)@([^@#:]*):([01]):(.*)$");
	-- Extra parentheses: GetValue of a missing key returns no value at all, and tostring() fails
	-- when given none (a player without BGE in a new game).
	local _, jetonAnnonce = string.match(tostring((cfg:GetValue("BGD_VERSION"))), "^([^@#:]*)@([^@#:]*)#");
	local repris = false;
	-- Drop protection on this machine (with POL, or the same drop level for every player).
	local departs = Civ6Proxy_PolActifs() == 1 or (Civ6Proxy_DepartsActifs ~= nil and Civ6Proxy_DepartsActifs() == 1);
	if version == nil or jeton ~= jetonAnnonce then
		-- No verdict of this game in our configuration: we did not launch it. Host now, with an
		-- announcement of this game: we take the verdict over.
		local vAnnonce = string.match(tostring((cfg:GetValue("BGD_VERSION"))), "^([^@#:]*)@[^@#:]*#[^@#:,]*$");
		if vAnnonce == nil or jetonAnnonce == nil or jetonAnnonce == "" then
			return;  -- pas d'annonce de notre salon : partie lancée sans notre proxy
		end
		version, jeton, liste = vAnnonce, jetonAnnonce, "";
		actif = (Civ6Proxy_PolActifs() == 1) and "1" or "0";
		verdict = version .. "@" .. jeton .. ":" .. actif .. ":";
		repris = true;
	end
	-- A verdict that differs from the local state is left as it is, but a player who joins later is
	-- still added to its list: the sync level and the drop protection of that player depend on it.
	if (actif == "1") ~= (Civ6Proxy_PolActifs() == 1) and not BGD_PARTIE.coupe then
		BGD_PartieJournal("verdict " .. verdict .. " différent de l'état local, verdict laissé tel quel");
	end
	local verdictDeparts = cfg:GetValue("BGD_VERDICT_DEPARTS");
	if Civ6Proxy_NiveauDeparts ~= nil and (repris or verdictDeparts ~= nil) then
		local niveau, dJeton, dActif = string.match(tostring(verdictDeparts), "^(%d+)@([^@#:]*):([01])$");
		if repris or niveau == nil or dJeton ~= jeton then
			-- Taken over with the verdict: our level and our own state.
			verdictDeparts = string.format("%d", Civ6Proxy_NiveauDeparts()) .. "@" .. jeton .. ":" .. (departs and "1" or "0");
			cfg:SetValue("BGD_VERDICT_DEPARTS", verdictDeparts);
			repris = true;
		elseif (dActif == "1") ~= departs and not BGD_PARTIE.coupe then
			BGD_PartieJournal("drop verdict " .. tostring(verdictDeparts) .. " differs from the local state, verdict left as it is");
		end
	end
	local jetons = {};
	for j in string.gmatch(liste, "[^,]+") do jetons[j] = true; end
	-- sansBGE : un humain signalé ici est sans BGE ; autreVersion : un humain connecté annonce une
	-- autre version de BGE dans cette partie.
	local ajoutes, sans, sansBGE, autreVersion, departsChange = {}, {}, false, false, false;
	local pings = GameConfiguration.GetValue("BGD_TEAM_PINGS");
	local occurrences = BGD_PartieOccurrences();
	for _, id in ipairs(GameConfiguration.GetMultiplayerPlayerIDs()) do
		local pc = PlayerConfigurations[id];
		if id ~= localID and pc ~= nil and (pc:IsHuman() or ((pings == true or pings == 1) and pc:GetSlotStatus() == SlotStatus.SS_OBSERVER)) and Network.IsPlayerConnected(id) then
			local v, jh, perso = BGD_PartieAnnonceDe(pc, occurrences);
			local parti = BGD_PartieDepart(id);
			if parti ~= nil and perso ~= nil and perso ~= parti then
				-- Annoncé de nouveau, ou un autre joueur qui s'est annoncé à sa place : plus noté parti.
				-- Sans annonce de l'occupant (un autre joueur pas encore annoncé), il le reste.
				BGD_PARTIE.partis[id], BGD_PARTIE.demandes[id] = nil, nil;
				parti = nil;
				local liste = BGD_PartieListeDeparts(cfg, id, nil);
				if liste ~= nil then
					cfg:SetValue("BGD_PARTIS", liste);
					departsChange = true;
				end
			elseif parti ~= nil and BGD_PARTIE.demandes[id] then
				v, jh, perso = nil, nil, nil;  -- annonce d'avant son départ : revenu sans BGE
			end
			if v ~= nil and jh == jeton and not jetons[perso] then
				jetons[perso] = true;
				table.insert(ajoutes, perso);
			end
			if v ~= nil and jh == jeton and v ~= version then
				autreVersion = true;
			end
			if v == version and jh == jeton then
				BGD_PARTIE.avertis[id] = nil;
			elseif actif == "1" and ((pc:GetReady() and parti == nil) or BGD_PARTIE.demandes[id]) and not BGD_PARTIE.avertis[id] then
				-- Prêt sans annonce : un joueur équipé s'annonce en ouvrant le salon, avant d'être prêt.
				-- Dans l'emplacement d'un joueur parti, seule la demande de la partie compte (en-tête).
				BGD_PARTIE.avertis[id] = true;
				table.insert(sans, Locale.Lookup(pc:GetPlayerName()));
				-- Aucune annonce de cette partie : sans BGE actif (une machine équipée et active s'annonce
				-- avant d'être prête, quelle que soit sa version).
				sansBGE = sansBGE or v == nil or jh ~= jeton;
			end
		end
	end
	-- Coupure des correctifs POL pour tous, pour un humain sans BGE, si l'hôte peut faire recharger
	-- tout le monde et qu'aucun humain connecté n'a une autre version de BGE (en-tête).
	local couper = sansBGE and not autreVersion and Civ6Proxy_CouperPol ~= nil and Civ6Proxy_ReloadAllReady ~= nil
		and Civ6Proxy_ReloadAllReady() == 1 and Civ6Proxy_PolActifs() == 1;
	if sansBGE and autreVersion then
		BGD_PartieJournal("POL left on: a connected player has another version of BGE, whose reload of everyone may not keep its check");
	end
	if departsChange and not (#ajoutes > 0 or repris or couper) then
		Network.BroadcastPlayerInfo();
		BGD_PartieJournal("players left: " .. tostring(cfg:GetValue("BGD_PARTIS")));
	end
	if #ajoutes > 0 or repris or couper then
		local nouveau = version .. "@" .. jeton .. ":" .. (couper and "0" or actif) .. ":" .. liste
			.. ((liste ~= "" and #ajoutes > 0) and "," or "") .. table.concat(ajoutes, ",");
		cfg:SetValue("BGD_VERDICT", nouveau);
		if couper then
			-- La machine sans BGE n'a pas non plus la protection des départs.
			local niveau, dJeton, dActif = string.match(tostring((cfg:GetValue("BGD_VERDICT_DEPARTS"))), "^(%d+)@([^@#:]*):([01])$");
			if niveau ~= nil and dActif == "1" then
				cfg:SetValue("BGD_VERDICT_DEPARTS", niveau .. "@" .. dJeton .. ":0");
				BGD_PartieJournal("drop verdict turned off: " .. niveau .. "@" .. dJeton .. ":0");
			end
		end
		Network.BroadcastPlayerInfo();
		BGD_PartieJournal((couper and "verdict turned off: " or repris and "verdict taken over as the new host: " or "verdict relayé : ") .. nouveau);
	end
	if couper then
		-- Après la diffusion du verdict : le rechargement le lit.
		BGD_PARTIE.coupe = Civ6Proxy_CouperPol() == 1;
		if not BGD_PARTIE.coupe then
			BGD_PartieJournal("POL off: the reload of everyone was refused, verdict off without it");
		end
	end
	if #sans > 0 then
		-- En anglais : chaque machine équipée l'affiche dans sa langue (ui_depart_chat.lua).
		local cle = couper and "LOC_BGD_CHAT_ARRIVEE_POL_COUPES" or "LOC_BGD_CHAT_ARRIVEE";
		local texte = "[COLOR_RED]BGE - " .. BGD_TxtAnglais(cle, table.concat(sans, ", ")) .. "[ENDCOLOR]";
		Network.SendChat(texte, ChatTargetTypes.CHATTARGET_ALL, -1);
		BGD_PartieJournal("message : " .. texte);
	end
end

-- Sync level (synchro_commune.rs): building missing objects in place and comparing city loyalty are on
-- if the host announces our level for this game, whatever the other players have. An announcement
-- counts if it is of the slot's player, and the level if it carries the announcement's personal token.
-- The host's is of this game if its verdict lists our token. Values left by a saved game pass none of
-- these. The host itself repairs nothing: -1.
local function BGD_PartieSynchro()
	if Civ6Proxy_FixerSynchro == nil or Civ6Proxy_NiveauSynchro == nil then return; end
	local function AvecHote(hote)
		if not GameConfiguration.IsNetworkMultiplayer() or GameConfiguration.IsPlayByCloud() or Network.IsGameHost() then
			return false;
		end
		local cm, ch = PlayerConfigurations[Network.GetLocalPlayerID()], PlayerConfigurations[hote];
		local niveau = Civ6Proxy_NiveauSynchro();
		if cm == nil or ch == nil or niveau == nil then return false; end
		niveau = string.format("%d", niveau);
		local occurrences = BGD_PartieOccurrences();
		local _, jetonHote, persoHote = BGD_PartieAnnonceDe(ch, occurrences);
		if jetonHote == nil or jetonHote == "" or persoHote == "" then return false; end
		local n, p = string.match(tostring((ch:GetValue("BGD_SYNCHRO"))), "^(%d+)#([^@#:,]*)$");
		if n ~= niveau or p ~= persoHote then return false; end
		local _, jeton, perso = BGD_PartieAnnonceDe(cm, occurrences);
		if jeton ~= jetonHote or perso == "" then return false; end
		local jetonVerdict, liste = string.match(tostring((ch:GetValue("BGD_VERDICT"))), "^[^@#:]*@([^@#:]*):[01]:(.*)$");
		if jetonVerdict ~= jetonHote then return false; end
		for j in string.gmatch(liste, "[^,]+") do
			if j == perso then return true; end
		end
		return false;
	end
	local hote = Network.GetGameHostPlayerID();
	local ok, oui = pcall(AvecHote, hote);
	Civ6Proxy_FixerSynchro(ok and oui and hote or -1);
	if not ok then BGD_PartieJournal("sync level: error: " .. tostring(oui)); end
end

if Civ6Proxy_PolActifs ~= nil then
	local function protege()
		pcall(BGD_PartieSynchro);
		local ok, err = pcall(BGD_PartieRelais);
		if not ok then
			BGD_PartieJournal("erreur : " .. tostring(err));
		end
	end
	Events.PlayerInfoChanged.Add(protege);
	Events.MultiplayerPlayerConnected.Add(protege);
	-- A player who joined while the host was loading announced itself before this block existed.
	Events.LoadScreenClose.Add(protege);
	Events.MultiplayerHostMigrated.Add(protege);
	-- The personal token of a player who leaves (every machine; the host also keeps it in BGD_PARTIS),
	-- and on the host whether that player, back, asks for the game.
	Events.MultiplayerPrePlayerDisconnected.Add(function(id)
		if id == nil or PlayerConfigurations[id] == nil or not GameConfiguration.IsNetworkMultiplayer() then return; end
		local _, _, perso = BGD_PartieAnnonce(PlayerConfigurations[id]);
		BGD_PARTIE.partis[id], BGD_PARTIE.demandes[id], BGD_PARTIE.avertis[id] = perso, nil, nil;
		local cfg = PlayerConfigurations[Network.GetLocalPlayerID()];
		if Network.IsGameHost() and cfg ~= nil and not GameConfiguration.IsPlayByCloud() then
			local liste = BGD_PartieListeDeparts(cfg, id, perso);
			if liste ~= nil then
				cfg:SetValue("BGD_PARTIS", liste);
				Network.BroadcastPlayerInfo();
				BGD_PartieJournal("players left: " .. liste);
			end
		end
	end);
	Events.MultiplayerSnapshotRequested.Add(function(id)
		if Network.IsGameHost() and id ~= nil and BGD_PartieDepart(id) ~= nil then
			BGD_PARTIE.demandes[id] = true;
			protege();
		end
	end);
	-- This context is loaded once the game is: the host's values are already here.
	pcall(BGD_PartieSynchro);
	-- A change of the host that no other event tells.
	if Events.TurnBegin ~= nil then Events.TurnBegin.Add(function() pcall(BGD_PartieSynchro); end); end
end

-- Problems BGE prevented on this machine, said to everyone in English (each machine with BGE shows
-- it in its language, ui_depart_chat.lua): a damaged network message that would have frozen the
-- game, a wipe of the game settings (messages.rs), a second copy of the game after the load
-- (snapshots.rs). The host logs the players still loading when its load screen closes: its launch
-- guard kept a second copy from them, which only loads twice if it lands after their load, so it
-- is not said. Something prevented before the game (lobby, load) is said at the first occasion. At
-- most one line of each kind per minute. Without chat (solo, hotseat, PlayByCloud), the log only.
-- The log names players by number, never by name.
--   Civ6Proxy_GardeMessages(), Civ6Proxy_GardeWipes(), Civ6Proxy_DoubleLoadRefused() -> how many
--   since the last call; Civ6Proxy_LaunchGuarded() -> "1,3" (host, once)
do
	local last = {};
	local function Name(id)
		local pc = PlayerConfigurations[id];
		return pc and Locale.Lookup(pc:GetPlayerName()) or ("#" .. tostring(id));
	end
	local function Prevented(kind, key, me)
		BGD_PartieJournal(kind .. " prevented for player " .. tostring(me));
		local now = os.clock();
		if last[kind] ~= nil and now - last[kind] < 60 then
			return;
		end
		last[kind] = now;
		if not GameConfiguration.IsNetworkMultiplayer() or GameConfiguration.IsPlayByCloud() then
			return;
		end
		local texte = "[COLOR_GREEN]BGE - " .. BGD_TxtAnglais(key, Name(me)) .. "[ENDCOLOR]";
		Network.SendChat(texte, ChatTargetTypes.CHATTARGET_ALL, -1);
		BGD_PartieJournal("message sent: " .. key);
	end
	local KINDS = {
		{ "freeze", Civ6Proxy_GardeMessages, "LOC_BGD_CHAT_GARDE" },
		{ "settings wipe", Civ6Proxy_GardeWipes, "LOC_BGD_CHAT_GARDE_CONFIG" },
		{ "double load", Civ6Proxy_DoubleLoadRefused, "LOC_BGD_CHAT_DOUBLE_LOAD" },
	};
	local function Local()
		for _, k in ipairs(KINDS) do
			local n = k[2] ~= nil and k[2]() or 0;
			if n ~= nil and n > 0 then
				Prevented(k[1], k[3], Network.GetLocalPlayerID());
			end
		end
	end
	local function LaunchGuarded()
		if Civ6Proxy_LaunchGuarded == nil or not Network.IsGameHost() then
			return;
		end
		local loading = {};
		for id in string.gmatch(tostring(Civ6Proxy_LaunchGuarded() or ""), "%d+") do
			id = tonumber(id);
			if Network.IsPlayerHotJoining(id) or Network.IsPlayerResyncing(id) then
				table.insert(loading, tostring(id));
			end
		end
		if #loading > 0 then
			BGD_PartieJournal("launch guard: no second copy for player(s) " .. table.concat(loading, ", ") .. ", still loading at the host's load end");
		end
	end
	local function Safely(f)
		return function()
			local ok, err = pcall(f);
			if not ok then
				BGD_PartieJournal("erreur : " .. tostring(err));
			end
		end
	end
	Events.GameCoreEventPublishComplete.Add(Safely(Local));
	Events.LoadScreenClose.Add(Safely(LaunchGuarded));
end

-- Links relayed through the host (startup_proxy/src/relink.rs): two players whose direct link
-- failed when one of them arrived go through the host for the rest of the game, and both are
-- disconnected if the host leaves. During the simultaneous turn start (ui_depart.lua: everyone
-- waits, orders are held, nothing is in flight between them), the lower player ID of each pair
-- rebuilds the direct link: it says so in the chat, starts the attempt, holds its "ready" signal
-- until the result (BGD_RelinkHolding, which ui_depart.lua checks before sending `.bgd_pret`; the
-- host waits at most 60 s, an attempt lasts at most 45 s), then says the result. On success,
-- `.bgd_relinked <a> <b>` goes to everyone (hidden by ui_depart_chat.lua), and every machine with
-- BGE removes the pair from its relay table. At most MAX_TRIES attempts per pair per game. The
-- simultaneous turn start requires every human to have the same BGE version, so both players of
-- the pair have it.
if Civ6Proxy_RelayedPairs ~= nil and Civ6Proxy_RelinkStart ~= nil and Civ6Proxy_RelinkState ~= nil
	and Civ6Proxy_RelayForgetPair ~= nil then
	local SIGNAL = ".bgd_relinked ";
	local MAX_TRIES = 3;
	local R = { tries = {}, turn = -1, queue = {}, current = nil };

	local function Name(id)
		local pc = PlayerConfigurations[id];
		return pc and Locale.Lookup(pc:GetPlayerName()) or ("#" .. tostring(id));
	end

	-- "<player>: BGE - …" to everyone, in English (each machine with BGE translates it on arrival).
	local function Say(color, key, p, ...)
		local text = color .. "BGE - " .. BGD_TxtAnglais(key, Name(p.a), Name(p.b), ...) .. "[ENDCOLOR]";
		Network.SendChat(text, ChatTargetTypes.CHATTARGET_ALL, -1);
		BGD_PartieJournal("message: " .. text);
	end

	local function Key(p)
		return p.a .. "-" .. p.b;
	end

	-- The pairs of the local table where this player has the lower ID, with the partner connected.
	local function MyPairs()
		local me = Network.GetLocalPlayerID();
		local t = {};
		for a, b in string.gmatch(tostring(Civ6Proxy_RelayedPairs() or ""), "(%d+)-(%d+)") do
			a, b = tonumber(a), tonumber(b);
			if a == me and Network.IsPlayerConnected(b) then
				table.insert(t, { a = a, b = b });
			end
		end
		return t;
	end

	local function Start(p)
		R.tries[Key(p)] = (R.tries[Key(p)] or 0) + 1;
		local pc = PlayerConfigurations[p.b];
		local steam = pc and tostring(pc:GetNetworkIdentifer() or "") or "";
		if not string.match(steam, "^%d+$") or Civ6Proxy_RelinkStart(p.b, steam) ~= 1 then
			BGD_PartieJournal("relink: attempt " .. Key(p) .. " not started (see the relink lines)");
			return false;
		end
		R.current = p;
		BGD_PartieJournal("relink: attempt " .. Key(p) .. " (" .. R.tries[Key(p)] .. "/" .. MAX_TRIES .. ")");
		Say("[COLOR_Civ6Yellow]", "LOC_BGD_CHAT_RELINK_DETECTED", p);
		return true;
	end

	-- True while an attempt is in progress: ui_depart.lua does not send `.bgd_pret` yet.
	-- Called when this machine would be ready, then twice a second while it holds.
	function BGD_RelinkHolding()
		local ok, holding = pcall(function()
			if not GameConfiguration.IsNetworkMultiplayer() or GameConfiguration.IsPlayByCloud() then
				return false;
			end
			if R.current ~= nil then
				local p = R.current;
				local state = Civ6Proxy_RelinkState(p.b);
				if state == 0 then
					return true;
				end
				R.current = nil;
				if state == 1 then
					Network.SendChat(SIGNAL .. p.a .. " " .. p.b, ChatTargetTypes.CHATTARGET_ALL, -1);
					Say("[COLOR_GREEN]", "LOC_BGD_CHAT_RELINK_FIXED", p);
				elseif (R.tries[Key(p)] or 0) >= MAX_TRIES then
					Say("[COLOR_RED]", "LOC_BGD_CHAT_RELINK_GAVE_UP", p, MAX_TRIES);
				else
					Say("[COLOR_RED]", "LOC_BGD_CHAT_RELINK_FAILED", p);
				end
			end
			local turn = Game.GetCurrentGameTurn();
			if R.turn ~= turn then
				R.turn = turn;
				R.queue = {};
				for _, p in ipairs(MyPairs()) do
					if (R.tries[Key(p)] or 0) < MAX_TRIES then
						table.insert(R.queue, p);
					end
				end
			end
			while #R.queue > 0 do
				if Start(table.remove(R.queue, 1)) then
					return true;
				end
			end
			return false;
		end);
		if not ok then
			BGD_PartieJournal("relink: error: " .. tostring(holding));
			R.current = nil;
			return false;
		end
		return holding;
	end

	-- Success announced by the initiator: the pair leaves the local table (the host's included).
	Events.MultiplayerChat.Add(function(fromPlayer, toPlayer, text, eTargetType)
		local ok, err = pcall(function()
			if type(text) ~= "string" or string.sub(text, 1, #SIGNAL) ~= SIGNAL then
				return;
			end
			local a, b = string.match(text, "^%.bgd_relinked (%d+) (%d+)");
			if a ~= nil and Civ6Proxy_RelayForgetPair(tonumber(a), tonumber(b)) == 1 then
				BGD_PartieJournal("relink: pair " .. a .. "-" .. b .. " removed (linked directly)");
			end
		end);
		if not ok then
			BGD_PartieJournal("relink: error: " .. tostring(err));
		end
	end);

	-- A direct link lost during the game no longer drops the player: the pair goes through the host
	-- (relink.rs, with the fixes on), and the next simultaneous turn start rebuilds it as above.
	-- Diagnostic builds: `relink_drop=<player>` in rollover_proxy.cfg closes our direct link to that
	-- player at our next turn, to try it without waiting for a real failure.
	if Civ6Proxy_RelinkDropTest ~= nil then
		Events.LocalPlayerTurnBegin.Add(function()
			pcall(Civ6Proxy_RelinkDropTest);
		end);
	end
end

-- Desyncs (sync_notes.rs, reload_all.rs). At a turn-end sync check, a client whose game has objects
-- the host's has not (or the other way round) asks for the host's whole game: the game would reload
-- that client alone, and a game loaded alone drifts away from the running ones. At that request,
-- still inside the turn-end sync, the host reloads everyone: it says why and starts the reload
-- natively (one request per player, one copy for all). The turn starts once every player has
-- loaded and its check of the loaded game has been compared. `.bgd_reload` is still said first, for
-- clients of 0.12.0, which ask for their copy and keep their check when they read it.
--   Civ6Proxy_SyncNotes() -> "player|major|checks in a row|missing|extra|categories" separated by
--                            ";", since the last call (host only)
--   Civ6Proxy_ReloadAllReady() -> 1 if this machine, as host, reloads everyone after a desync
--   Civ6Proxy_ReloadAllState(turn, player) -> for that player's request: 0 not now (no turn-end sync
--                            running), 1 can start, 2 the player is in the running reload, 3 this
--                            turn's reloads did not hold, 4 others still load the last copy,
--                            5 not every player has this version of BGE, 6 a player left during
--                            this turn
--   Civ6Proxy_ReloadAllStart(turn, player) -> same values; 1 when started
--   Civ6Proxy_ReloadAllRecheck(turn, player) -> a player left: the host stops waiting for it, and
--                            reloads nobody in that turn
--   Civ6Proxy_RejoinKeepCheck() -> the next load keeps its sync check
if Civ6Proxy_SyncNotes ~= nil then
	local RELOAD = ".bgd_reload ";
	local S = { last = {} };

	local function IsHost()
		return Network.GetLocalPlayerID() == Network.GetGameHostPlayerID();
	end

	local function Name(id)
		local pc = PlayerConfigurations[id];
		return pc and Locale.Lookup(pc:GetPlayerName()) or ("#" .. tostring(id));
	end

	local function Safely(f)
		return function(...)
			local ok, err = pcall(f, ...);
			if not ok then
				BGD_PartieJournal("sync: error: " .. tostring(err));
			end
		end
	end

	local function Send(text)
		if GameConfiguration.IsNetworkMultiplayer() and not GameConfiguration.IsPlayByCloud() then
			Network.SendChat(text, ChatTargetTypes.CHATTARGET_ALL, -1);
		end
	end

	-- Host: the hook's notes, kept per player for the reload that may follow.
	local function Drain()
		local notes = Civ6Proxy_SyncNotes();
		if notes == nil or notes == "" or not IsHost() then
			return;
		end
		for note in string.gmatch(notes, "[^;]+") do
			local p, n, streak, missing, extra, list = string.match(note, "^(%-?%d+)|(%d+)|(%d+)|(%d+)|(%d+)|(.*)$");
			p, missing, extra = tonumber(p), tonumber(missing), tonumber(extra);
			if p ~= nil and missing ~= nil and extra ~= nil then
				S.last[p] = { turn = Game.GetCurrentGameTurn(), missing = missing, extra = extra };
				BGD_PartieJournal("sync: player " .. p .. ": " .. n .. " major archive(s) repaired (" .. list .. "), " .. streak
					.. " in a row; " .. missing .. " object(s) missing, " .. extra .. " extra");
			end
		end
	end

	-- Host: a client asks for the host's whole game after a desync: everyone reloads.
	Events.MultiplayerSnapshotRequested.Add(Safely(function(playerID)
		if not IsHost() or playerID == nil or playerID < 0 or playerID == Network.GetLocalPlayerID() then
			return;
		end
		Drain();
		if Civ6Proxy_ReloadAllReady == nil or Civ6Proxy_ReloadAllReady() ~= 1 or Civ6Proxy_ReloadAllStart == nil then
			BGD_PartieJournal("sync: player " .. playerID .. " reloads alone (reload_all off)");
			return;
		end
		local turn = Game.GetCurrentGameTurn();
		local state = Civ6Proxy_ReloadAllState(turn, playerID);
		if state == 2 then
			return;  -- a request of the reload that is running
		end
		if state == 3 then
			BGD_PartieJournal("sync: player " .. playerID .. " still differs after turn " .. turn .. "'s reloads of everyone; it reloads alone");
			return;
		end
		if state == 5 then
			BGD_PartieJournal("sync: player " .. playerID .. " reloads alone (not every player has this version of BGE)");
			return;
		end
		if state == 6 then
			BGD_PartieJournal("sync: player " .. playerID .. " reloads alone (a player left during turn " .. turn .. ")");
			return;
		end
		if state == 4 then
			BGD_PartieJournal("sync: player " .. playerID .. " differs after its load while others still load; it reloads alone");
			return;
		end
		if state ~= 1 then
			BGD_PartieJournal("sync: player " .. playerID .. " asked for the host's game outside a turn-end sync (join or remap)");
			return;
		end
		local last = S.last[playerID];
		if last ~= nil and last.turn == turn and last.missing + last.extra > 0 then
			local text = "[COLOR_Civ6Yellow]BGE - " .. BGD_TxtAnglais("LOC_BGD_CHAT_SYNC_RELOAD_ALL", Name(playerID), last.missing, last.extra) .. "[ENDCOLOR]";
			BGD_PartieJournal("message sent: LOC_BGD_CHAT_SYNC_RELOAD_ALL for player " .. playerID);
			Send(text);
		end
		S.last[playerID] = nil;
		BGD_PartieJournal("sync: player " .. playerID .. " out of sync: the host reloads everyone");
		Send(RELOAD .. tostring(turn));
		if Civ6Proxy_ReloadAllStart(turn, playerID) ~= 1 then
			BGD_PartieJournal("sync: the reload of everyone did not start");
		end
	end));

	-- Host: the sync round does not wait for a player that left, and nobody is reloaded in that turn.
	Events.MultiplayerPrePlayerDisconnected.Add(Safely(function(playerID)
		if IsHost() and Civ6Proxy_ReloadAllRecheck ~= nil then
			Civ6Proxy_ReloadAllRecheck(string.format("%.0f", Game.GetCurrentGameTurn()), string.format("%.0f", tonumber(playerID) or -1));
		end
	end));

	-- Client: the host reloads everyone. Kept check; one request, for a host of 0.12.0 that waits for it.
	Events.MultiplayerChat.Add(Safely(function(fromPlayer, toPlayer, text)
		if type(text) ~= "string" or IsHost() or fromPlayer ~= Network.GetGameHostPlayerID()
			or string.sub(text, 1, #RELOAD) ~= RELOAD then
			return;
		end
		if Civ6Proxy_RejoinKeepCheck ~= nil then
			Civ6Proxy_RejoinKeepCheck();
		end
		local me = Network.GetLocalPlayerID();
		if Network.IsPlayerResyncing(me) or Network.IsPlayerHotJoining(me) then
			BGD_PartieJournal("sync: the host reloads everyone; this game already waits for its copy");
			return;
		end
		BGD_PartieJournal("sync: the host reloads everyone; this game asks for its copy");
		Network.RequestSnapshot();
	end));

	-- Host: reloads of everyone started by the volume of repairs (resynchro_volume.rs), and their pause.
	--   Civ6Proxy_ResyncVolume(turn) -> notes the turn; "R|player|archives|KB" (reload started, read
	--                            after it) or "P|player|archives|KB|turn" (paused until that turn),
	--                            separated by ";"
	local function Volume()
		if Civ6Proxy_ResyncVolume == nil or not IsHost() then
			return;
		end
		local annonces = Civ6Proxy_ResyncVolume(Game.GetCurrentGameTurn());
		if annonces == nil or annonces == "" then
			return;
		end
		for a in string.gmatch(annonces, "[^;]+") do
			local kind, p, n, ko, reprise = string.match(a, "^(%a)|(%-?%d+)|(%d+)|(%d+)|?(%d*)$");
			p = tonumber(p);
			if kind == "R" and p ~= nil then
				BGD_PartieJournal("message sent: LOC_BGD_CHAT_SYNC_RELOAD_VOLUME for player " .. p);
				Send("[COLOR_Civ6Yellow]BGE - " .. BGD_TxtAnglais("LOC_BGD_CHAT_SYNC_RELOAD_VOLUME", Name(p), n, ko) .. "[ENDCOLOR]");
			elseif kind == "P" and p ~= nil and reprise ~= "" then
				BGD_PartieJournal("message sent: LOC_BGD_CHAT_SYNC_RELOAD_PAUSE for player " .. p);
				Send("[COLOR_Civ6Yellow]BGE - " .. BGD_TxtAnglais("LOC_BGD_CHAT_SYNC_RELOAD_PAUSE", Name(p), n, ko, reprise) .. "[ENDCOLOR]");
			end
		end
	end

	Events.GameCoreEventPublishComplete.Add(Safely(Drain));
	Events.GameCoreEventPublishComplete.Add(Safely(Volume));
end

-- A player who drops keeps a human slot when every player has BGE (the GameCore proxy's drop_slot):
-- the game's AI no longer plays for it, so nobody ends its turn. The host does, once every
-- connected human has ended its own. Without that fix a dropped player's slot is a computer's and
-- nothing here applies.
--   Civ6Proxy_EndTurnFor(player) -> 1 if the player's turn was active and its end was sent
if Civ6Proxy_EndTurnFor ~= nil then
	local ended = {};  -- player -> game turn whose end was sent, until that turn is active again

	local function Check()
		if Network.GetLocalPlayerID() ~= Network.GetGameHostPlayerID() or not GameConfiguration.IsNetworkMultiplayer()
			or GameConfiguration.IsPlayByCloud() or GameConfiguration.IsPaused() then
			return;
		end
		local absent, waiting = {}, false;
		for _, id in ipairs(PlayerManager.GetAliveMajorIDs()) do
			local pc, p = PlayerConfigurations[id], Players[id];
			if pc ~= nil and p ~= nil and pc:GetSlotStatus() == SlotStatus.SS_TAKEN and p:IsTurnActive() then
				if Network.IsPlayerConnected(id) then
					waiting = true;
				else
					table.insert(absent, id);
				end
			end
		end
		if waiting then
			return;
		end
		local turn = Game.GetCurrentGameTurn();
		for _, id in ipairs(absent) do
			if ended[id] ~= turn then
				ended[id] = turn;
				local sent = Civ6Proxy_EndTurnFor(id);
				BGD_PartieJournal("absent: turn " .. turn .. ", player " .. id .. " is not connected: its turn "
					.. (sent == 1 and "was ended by the host" or "could not be ended"));
			end
		end
	end

	local function Safely()
		local ok, err = pcall(Check);
		if not ok then
			BGD_PartieJournal("absent: error: " .. tostring(err));
		end
	end
	for _, name in ipairs({ "PlayerTurnDeactivated", "MultiplayerPrePlayerDisconnected", "GameCoreEventPublishComplete" }) do
		if Events[name] ~= nil then
			Events[name].Add(Safely);
		end
	end
	-- A turn made active again within the same game turn (the World Congress) is ended again.
	if Events.PlayerTurnActivated ~= nil then
		Events.PlayerTurnActivated.Add(function(id)
			ended[id] = nil;
		end);
	end
end

-- Bigger network chunks (16 KB, startup_proxy/src/debit_steam.rs). A receiver with the
-- game's 2 KB receive buffer crashes on a bigger chunk, so they are only sent in a game, with POL on
-- (the host's verdict), and only while every other connected player announces this machine's version
-- of BGE under its own identity (its Steam ID). Any other case gives an empty list: the game's chunk
-- size. The proxy also goes back to it at the first Steam packet of a peer outside the list.
-- A player back with the announcement it left with (BGD_PartieDepart) may have come back without
-- BGE, under the same Steam ID: empty list until it announces itself again.
--   Civ6Proxy_MorceauxReseau(ids) -> "id,id" Steam IDs of the other connected players, or ""
if Civ6Proxy_MorceauxReseau ~= nil then
	local last = nil;

	local function Announce(pc)
		return string.match(tostring((pc:GetValue("BGD_VERSION"))), "^([^@#:]*)@([^@#:]*)#([^@#:,]*)$");
	end

	local function Peers()
		if not GameConfiguration.IsNetworkMultiplayer() or GameConfiguration.IsPlayByCloud()
			or Civ6Proxy_PolActifs() ~= 1 then
			return "";
		end
		local me = Network.GetLocalPlayerID();
		local mine = PlayerConfigurations[me] and Announce(PlayerConfigurations[me]);
		if mine == nil then return ""; end
		local ids = {};
		for _, id in ipairs(GameConfiguration.GetMultiplayerPlayerIDs()) do
			if id ~= me and Network.IsPlayerConnected(id) then
				local pc = PlayerConfigurations[id];
				local steam = pc and pc.GetNetworkIdentifer ~= nil and tostring(pc:GetNetworkIdentifer() or "") or "";
				local version, _, perso = nil, nil, nil;
				if pc ~= nil then version, _, perso = Announce(pc); end
				local ident = perso and string.match(perso, "~(%d+)$");
				if version ~= mine or not string.match(steam, "^%d+$") or ident ~= steam
					or (perso ~= nil and BGD_PartieDepart(id) == perso) then
					return "";
				end
				table.insert(ids, steam);
			end
		end
		return table.concat(ids, ",");
	end

	local function Update()
		local ok, ids = pcall(Peers);
		if not ok then
			BGD_PartieJournal("chunks: error: " .. tostring(ids));
			ids = "";
		end
		if ids ~= last then
			last = ids;
			Civ6Proxy_MorceauxReseau(ids);
		end
	end

	for _, name in ipairs({ "LoadScreenClose", "PlayerInfoChanged", "MultiplayerPlayerConnected",
		"MultiplayerPrePlayerDisconnected", "MultiplayerPostPlayerDisconnected", "MultiplayerHostMigrated", "TurnBegin" }) do
		if Events[name] ~= nil then
			Events[name].Add(Update);
		end
	end
end

-- Compact end-of-turn sync check and compressed repairs (startup_proxy/src/synchro_compacte.rs). A
-- machine without them would misread both, so they are only used with the players that announce this
-- machine's version of BGE under their own identity (their Steam ID), and this machine's compact
-- protocol with their token of the lobby (BGD_SYNCHRO_COMPACTE, salon.lua), in a network game with
-- POL on. The protocol is announced apart from the version: a build of the same version without
-- them, or a machine whose hooks are not in, announces none and is not counted. As for the chunks, a
-- player back with the announcement they left with does not count: they may be on the stock game.
-- Every other player keeps the game's own messages.
--   Civ6Proxy_SynchroCompacte(ids) -> "id,id" player IDs of those players, or ""
if Civ6Proxy_SynchroCompacte ~= nil then
	local last = nil;

	local function Announce(pc)
		return string.match(tostring((pc:GetValue("BGD_VERSION"))), "^([^@#:]*)@([^@#:]*)#([^@#:,]*)$");
	end

	local function Equipped()
		if not GameConfiguration.IsNetworkMultiplayer() or GameConfiguration.IsPlayByCloud()
			or Civ6Proxy_PolActifs() ~= 1 then
			return "";
		end
		local me = Network.GetLocalPlayerID();
		local mine = PlayerConfigurations[me] and Announce(PlayerConfigurations[me]);
		if mine == nil then return ""; end
		local protocol = string.match(tostring((PlayerConfigurations[me]:GetValue("BGD_SYNCHRO_COMPACTE"))), "^(%d+)#");
		if protocol == nil or protocol == "0" then return ""; end
		local ids = {};
		for _, id in ipairs(GameConfiguration.GetMultiplayerPlayerIDs()) do
			if id ~= me and Network.IsPlayerConnected(id) then
				local pc = PlayerConfigurations[id];
				local steam = pc and pc.GetNetworkIdentifer ~= nil and tostring(pc:GetNetworkIdentifer() or "") or "";
				local version, _, perso = nil, nil, nil;
				if pc ~= nil then version, _, perso = Announce(pc); end
				local ident = perso and string.match(perso, "~(%d+)$");
				if version == mine and string.match(steam, "^%d+$") and ident == steam
					and pc:GetValue("BGD_SYNCHRO_COMPACTE") == protocol .. "#" .. perso
					and not (perso ~= nil and BGD_PartieDepart(id) == perso) then
					table.insert(ids, tostring(id));
				end
			end
		end
		return table.concat(ids, ",");
	end

	local function Update()
		local ok, ids = pcall(Equipped);
		if not ok then
			BGD_PartieJournal("compact sync: error: " .. tostring(ids));
			ids = "";
		end
		if ids ~= last then
			last = ids;
			Civ6Proxy_SynchroCompacte(ids);
		end
	end

	for _, name in ipairs({ "LoadScreenClose", "PlayerInfoChanged", "MultiplayerPlayerConnected",
		"MultiplayerPrePlayerDisconnected", "MultiplayerPostPlayerDisconnected", "MultiplayerHostMigrated", "TurnBegin" }) do
		if Events[name] ~= nil then
			Events[name].Add(Update);
		end
	end
end
