-- Test hors jeu de src/presets_equipes.lua (équipes des presets d'équipe de MPH, posées par l'hôte)
-- et de src/presets_taille.lua (nombre de cités-États gardé quand la taille de carte ne change pas).
--   lua startup_proxy/tests/test_presets_mph.lua
local function ReadFile(path)
	local f = assert(io.open(path, "rb"));
	local s = f:read("a");
	f:close();
	return s;
end

local dir = (arg and arg[0] or ""):match("^(.*)[/\\]") or ".";
local EQUIPES = ReadFile(dir .. "/../src/presets_equipes.lua");
local TAILLE = ReadFile(dir .. "/../src/presets_taille.lua");

local failures = 0;
local function Check(name, ok)
	print((ok and "ok      " or "ECHEC   ") .. name);
	if not ok then failures = failures + 1; end
end

local SS = { SS_TAKEN = 1, SS_COMPUTER = 2, SS_OPEN = 3, SS_CLOSED = 4, SS_OBSERVER = 5 };

-- Salon simulé : `n` emplacements majeurs, réglage actif, hôte en session.
local function NewSalon(n)
	local config, joueurs, ecoutes, diffuses, journal = { MPH_PRESET = 0 }, {}, {}, {}, {};
	local reglage, hote, session, moi, demandes = 1, true, true, 0, {};
	local function Joueur(id)
		local p = { team = -1, statut = id == 0 and SS.SS_TAKEN or SS.SS_OPEN, niveau = 1 };
		function p:GetCivilizationLevelTypeID() return self.niveau; end
		function p:GetLeaderTypeName() return self.leader or "LEADER_RANDOM"; end
		function p:GetSlotStatus() return self.statut; end
		function p:GetTeam() return self.team; end
		function p:SetTeam(t) self.team = t; for _, f in ipairs(ecoutes.info or {}) do f(id); end end
		return p;
	end
	for id = 0, 11 do joueurs[id] = Joueur(id); end
	local participants = n;
	local function Evenement(nom)
		return { Add = function(f) ecoutes[nom] = ecoutes[nom] or {}; table.insert(ecoutes[nom], f); end };
	end
	local env = {
		pcall = pcall, print = function() end, tostring = tostring, type = type, ipairs = ipairs, table = table,
		Events = { GameConfigChanged = Evenement("config"), PlayerInfoChanged = Evenement("info") },
		GameConfiguration = {
			GetValue = function(k) return config[k]; end,
			GetParticipatingPlayerIDs = function() local t = {}; for id = 0, participants - 1 do t[#t + 1] = id; end return t; end,
			IsNetworkMultiplayer = function() return true; end,
			IsSavedGame = function() return false; end,
			GetGameState = function() return 0; end,
		},
		GameStateTypes = { GAMESTATE_PREGAME = 0 },
		PlayerConfigurations = joueurs,
		CivilizationLevelTypes = { CIVILIZATION_LEVEL_FULL_CIV = 1 },
		SlotStatus = SS,
		Network = {
			IsInSession = function() return session; end,
			GetLocalPlayerID = function() return moi; end,
			GetChangePlayerID = function() return demandes[#demandes] or -1; end,
			RequestPlayerIDChange = function(id) demandes[#demandes + 1] = id; end,
			IsGameHost = function() return hote; end,
			BroadcastPlayerInfo = function(id) diffuses[#diffuses + 1] = id; end,
		},
		Civ6Proxy_EquipesPresets = function() return reglage; end,
		Civ6Proxy_Journal = function(t) journal[#journal + 1] = t; end,
	};
	assert(load(EQUIPES, "@presets_equipes.lua", "t", env))();
	local s = {
		joueurs = joueurs, diffuses = diffuses, journal = journal,
		preset = function(p) config.MPH_PRESET = p; for _, f in ipairs(ecoutes.config) do f(); end end,
		taille = function(k) participants = k; for _, f in ipairs(ecoutes.config) do f(); end end,
		reglage = function(v) reglage = v; end,
		client = function() hote = false; end,
		demandes = demandes,
		equipes = function()
			local t = {};
			for id = 0, participants - 1 do t[#t + 1] = joueurs[id].team + 1; end
			return table.concat(t, "");
		end,
	};
	return s;
end

do
	local s = NewSalon(4);
	s.preset(9);
	Check("PPL Team en 2v2 : 1-2-2-1", s.equipes() == "1221" and #s.diffuses == 4);
	s.taille(6);
	Check("passage en 3v3 : 1-2-2-1-1-2", s.equipes() == "122112");
	s.taille(8);
	Check("passage en 4v4 : 1-2-2-1-2-1-1-2", s.equipes() == "12212112");
	s.joueurs[0]:SetTeam(1);
	Check("équipe changée à la main : gardée", s.equipes() == "22212112");
	s.preset(0);
	s.preset(3);
	Check("autre preset d'équipe (Squadrons CivFR) : reposées", s.equipes() == "12212112");
	Check("journal", (s.journal[#s.journal] or ""):find("preset 3", 1, true) ~= nil);
end

do
	local s = NewSalon(2);
	s.preset(8);
	Check("PPL Duel : 1-2", s.equipes() == "12");
	s = NewSalon(4);
	s.preset(8);
	Check("PPL Duel à 4 emplacements : 1-2-2-1", s.equipes() == "1221");
	s = NewSalon(5);
	s.preset(9);
	Check("5 emplacements : pas de motif, rien", s.equipes() == "00000");
	s = NewSalon(4);
	s.reglage(0);
	s.preset(1);
	Check("réglage coupé : rien", s.equipes() == "0000");
	s = NewSalon(4);
	s.client();
	s.preset(4);
	Check("client : rien", s.equipes() == "0000" and #s.diffuses == 0);
	s = NewSalon(4);
	s.joueurs[1].statut = SS.SS_OBSERVER;
	s.taille(5);
	s.preset(9);
	Check("observateur hors du compte", s.equipes() == "10221");
	-- Spectateurs de BSM : sans équipe.
	s = NewSalon(6);
	s.joueurs[0].leader = "LEADER_SPECTATOR";
	s.joueurs[5].leader = "LEADER_SPECTATOR";
	s.preset(9);
	Check("spectateurs hors du motif : 2v2 sur les 4 autres", s.equipes() == "012210");
end

-- L'hôte garde son emplacement : aucun preset ne demande de swap (retiré, voir startup_proxy/README.md).
for _, preset in ipairs({ 1, 3, 4, 8, 9 }) do
	local s = NewSalon(4);
	s.preset(preset);
	s.taille(6);
	Check("preset " .. preset .. " : pas de swap demandé", #s.demandes == 0 and s.equipes() == "122112");
end

-- Taille de carte : bornes Duel 0-6 (défaut 3), Small 0-14 (défaut 9), Standard 0-18 (défaut 12).
local BORNES = { DUEL = { 0, 6, 3 }, SMALL = { 0, 14, 9 }, STANDARD = { 0, 18, 12 } };
local function NewTaille(taille, cs, vue)
	local game, map, diffusions = { CITY_STATE_COUNT = cs, BGD_CS_TAILLE = vue }, { MAP_SIZE = taille }, 0;
	local env = {
		pcall = pcall, print = function() end, tostring = tostring, type = type,
		GameConfiguration = { GetValue = function(k) return game[k]; end, SetValue = function(k, v) game[k] = v; end },
		MapConfiguration = {
			GetValue = function(k) return map[k]; end,
			GetMinMinorPlayers = function() return map.min; end,
			GetMaxMinorPlayers = function() return map.max; end,
		},
		Network = { BroadcastGameConfig = function() diffusions = diffusions + 1; end },
	};
	-- MapSize_ValueChanged du jeu : bornes et défaut de la taille courante.
	env.MapSize_ValueChanged = function()
		local b = BORNES[map.MAP_SIZE];
		map.min, map.max = b[1], b[2];
		game.CITY_STATE_COUNT = b[3];
		diffusions = diffusions + 1;
	end;
	assert(load(TAILLE, "@presets_taille.lua", "t", env))();
	return env, game, map;
end

do
	local env, game, map = NewTaille("SMALL", 6, nil);
	env.MapSize_ValueChanged({});
	Check("taille jamais vue : défaut du jeu", game.CITY_STATE_COUNT == 9 and game.BGD_CS_TAILLE == "SMALL");
	game.CITY_STATE_COUNT = 6;
	env.MapSize_ValueChanged({});
	Check("même taille (ouverture du salon) : choix de l'hôte gardé", game.CITY_STATE_COUNT == 6);
	map.MAP_SIZE = "STANDARD";
	env.MapSize_ValueChanged({});
	Check("taille changée : défaut de la nouvelle taille", game.CITY_STATE_COUNT == 12);
	map.MAP_SIZE = "DUEL";
	game.CITY_STATE_COUNT = 12;
	game.BGD_CS_TAILLE = "DUEL";
	env.MapSize_ValueChanged({});
	Check("même taille mais nombre hors bornes : défaut", game.CITY_STATE_COUNT == 3);
	assert(load(TAILLE, "@presets_taille.lua", "t", env))();
	game.CITY_STATE_COUNT = 5;
	env.MapSize_ValueChanged({});
	Check("bloc relu : pas d'enveloppe double", game.CITY_STATE_COUNT == 5);
end

print(failures == 0 and "tout est bon" or (failures .. " échec(s)"));
os.exit(failures == 0 and 0 or 1);
