-- ===========================================================================
-- BetterGameExperience : équipes des presets d'équipe de Multiplayer Helper, ajouté à la fin du
-- HostGame.lua de MPH par le proxy de démarrage (startup_proxy/src/presets_mph.rs). Fonctions
-- natives :
--   Civ6Proxy_EquipesPresets() -> 1 si le réglage equipes_presets est actif, sinon 0
--   Civ6Proxy_Journal(texte) -> écrit dans RolloverProxy.log
--
-- Quand l'hôte choisit CWC (MPH_PRESET 1), Squadrons CivFR (3), CPL Premier League (4), PPL Duel (8)
-- ou PPL Team (9), ou quand le nombre d'emplacements change sous l'un d'eux, les équipes sont posées
-- dans l'ordre des emplacements : 1v1 1-2 (Est contre Ouest de PPL Duel), 2v2 1-2-2-1, 3v3 1-2-2-1-1-2, 4v4 1-2-2-1-2-1-1-2. Hors de ces
-- changements, rien n'est réécrit : une équipe modifiée à la main reste. L'hôte seul écrit et
-- diffuse ; le contexte HostGame vit tout le salon et reçoit ses événements.
-- ===========================================================================
(function()
local ok, err = pcall(function()
	if Events == nil or GameConfiguration == nil or PlayerConfigurations == nil or Events.GameConfigChanged == nil then
		return;
	end

	local function J(texte)
		if Civ6Proxy_Journal ~= nil then
			Civ6Proxy_Journal("presets : " .. texte);
		end
	end

	-- Équipes affichées 1 et 2 = identifiants 0 et 1.
	local MOTIFS = {
		[2] = { 1, 2 },
		[4] = { 1, 2, 2, 1 },
		[6] = { 1, 2, 2, 1, 1, 2 },
		[8] = { 1, 2, 2, 1, 2, 1, 1, 2 },
	};
	local PRESETS = { [1] = true, [3] = true, [4] = true, [8] = true, [9] = true };

	-- Emplacements de civilisation majeure qui jouent ou attendent un joueur, dans l'ordre. Les
	-- spectateurs de Better Spectator Mod (LEADER_SPECTATOR) n'ont pas d'équipe à jouer : ils
	-- sont sautés.
	local function Emplacements()
		local ids = {};
		for _, id in ipairs(GameConfiguration.GetParticipatingPlayerIDs()) do
			local pc = PlayerConfigurations[id];
			if pc ~= nil and pc:GetCivilizationLevelTypeID() == CivilizationLevelTypes.CIVILIZATION_LEVEL_FULL_CIV
				and pc:GetLeaderTypeName() ~= "LEADER_SPECTATOR" then
				local s = pc:GetSlotStatus();
				if s == SlotStatus.SS_TAKEN or s == SlotStatus.SS_COMPUTER or s == SlotStatus.SS_OPEN then
					table.insert(ids, id);
				end
			end
		end
		table.sort(ids);
		return ids;
	end

	-- Dernière composition traitée : preset et emplacements. Posée avant d'écrire, pour que les
	-- PlayerInfoChanged de nos propres SetTeam ne relancent rien.
	local signature = nil;

	local function Appliquer()
		if Civ6Proxy_EquipesPresets == nil or Civ6Proxy_EquipesPresets() ~= 1 then
			signature = nil;
			return;
		end
		if Network.IsInSession() and not Network.IsGameHost() then return; end
		if GameConfiguration.IsNetworkMultiplayer ~= nil and not GameConfiguration.IsNetworkMultiplayer() then return; end
		if GameConfiguration.IsSavedGame ~= nil and GameConfiguration.IsSavedGame() then return; end
		if GameConfiguration.GetGameState() ~= GameStateTypes.GAMESTATE_PREGAME then return; end

		local preset = GameConfiguration.GetValue("MPH_PRESET");
		local ids = Emplacements();
		local motif = PRESETS[preset] and MOTIFS[#ids] or nil;
		local sig = motif and (tostring(preset) .. ":" .. table.concat(ids, ",")) or nil;
		if sig == signature then return; end
		signature = sig;
		if motif == nil then return; end

		local poses = {};
		for i, id in ipairs(ids) do
			local equipe = motif[i] - 1;
			local pc = PlayerConfigurations[id];
			if pc:GetTeam() ~= equipe then
				pc:SetTeam(equipe);
				if Network.IsInSession() then
					Network.BroadcastPlayerInfo(id);
				end
			end
			table.insert(poses, id .. "=" .. motif[i]);
		end
		J("preset " .. tostring(preset) .. ", équipes " .. table.concat(poses, " "));
	end

	local function Sur()
		local ok2, err2 = pcall(Appliquer);
		if not ok2 then
			J("erreur : " .. tostring(err2));
		end
	end
	Events.GameConfigChanged.Add(Sur);
	if Events.PlayerInfoChanged ~= nil then
		Events.PlayerInfoChanged.Add(Sur);
	end
end);
if not ok then
	print("BGE presets echec " .. tostring(err));
	if Civ6Proxy_Journal ~= nil then
		Civ6Proxy_Journal("presets : erreur au chargement : " .. tostring(err));
	end
end
end)();
