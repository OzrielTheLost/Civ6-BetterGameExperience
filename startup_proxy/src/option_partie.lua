-- ===========================================================================
-- BetterGameDLLs : options de partie « No First/Last moves (BGE) » (BGD_DEPART_SIMULTANE, voir
-- depart_tour/README.md), « Disable Advanced UI indicators (BGE) » (BGD_INDICATEURS_OFF), signaux
-- d'équipe (BGD_TEAM_PINGS), « Fair Wonders & Great People (BGE) » (BGD_PRIORITES_TOUR, voir
-- analyses/priorites_tour/README.md), « Minimum War Duration (BGE) » (BGD_DUREE_GUERRE, menu
-- déroulant, voir analyses/duree_guerre/README.md) et délégations des coéquipiers acceptées
-- (BGD_DELEGATIONS_EQUIPE), ajoutées à la fin de SetupParameters.lua (ou de son
-- remplaçant du même nom, celui de MPH) par le proxy de démarrage (startup_proxy/src/salon.rs).
-- Fonctions natives :
--   Civ6Proxy_Journal(texte) -> écrit dans RolloverProxy.log
--   Civ6Proxy_Actif() -> 1 si BetterGameExperience est actif sur cette machine, sinon 0 ; les options
--     sont alors grisées (hôte qui a désactivé BGE)
--   Civ6Proxy_PolActifs() -> verdict POL courant ; Civ6Proxy_Version() -> version active locale
--
-- Les options de partie sont les lignes de la table Parameters de la base Configuration, lues par
-- Data_DiscoverParameters. Le proxy n'est pas un mod : avant chaque lecture, on y insère la ligne
-- si elle manque (la base est reconstruite à chaque changement de mods), puis on vide le cache des
-- requêtes de SetupParameters. Multijoueur en réseau seulement. Une machine sans BetterGameDLLs n'a
-- pas la ligne : elle ne voit pas l'option et ignore la valeur, qui voyage dans la config de partie
-- comme toute clé de mod. Pour BGD_DEPART_SIMULTANE, la valeur seule n'active rien : il faut aussi
-- que tous les humains aient BetterGameDLLs à la même version (ui_depart.lua, en partie).
-- BGD_INDICATEURS_OFF et BGD_DELEGATIONS_EQUIPE s'appliquent seules (`sansPol`) : la première ne fait
-- que masquer des affichages de BetterGameDLLs, la seconde clique Accepter à la place du joueur.
-- BGD_PRIORITES_TOUR change la simulation : lue une fois par chargement (chargement.lua), sans effet
-- sans les correctifs POL, et figée au lancement. BGD_DUREE_GUERRE de même ; sa valeur est un entier.
-- La valeur que lui donne chaque preset de Multiplayer Helper se règle dans PRESETS_GUERRE, plus bas.
-- Tout passe par pcall : en cas d'échec, l'option manque et le reste de l'écran est intact.
-- ===========================================================================
do
local BGD_OptionOk, BGD_OptionErr = pcall(function()
	-- Le garde est posé sur la table SetupParameters, pas dans une globale : chaque inclusion de
	-- SetupParameters.lua recrée la table (« SetupParameters = {} »), sans nos enveloppes. Avec un
	-- drapeau global, la deuxième inclusion s'arrêtait là et la table utilisée par le salon restait
	-- sans enveloppe (options jamais grisées). Pas de rawget : HavokScript ne l'a pas (tout le bloc
	-- échouait, options absentes) ; SetupParameters n'a pas de métatable, l'accès simple suffit.
	if SetupParameters == nil or SetupParameters.Data_DiscoverParameters == nil or SetupParameters.BGD_OptionPartie ~= nil then
		return;
	end
	SetupParameters.BGD_OptionPartie = true;

	local function J(texte)
		if Civ6Proxy_Journal ~= nil then
			Civ6Proxy_Journal("option : " .. texte);
		end
	end

	-- Départ et fin simultanés (ui_depart.lua), cochée par défaut : l'hôte peut la décocher.
	-- Indicateurs avancés coupés pour tous (BGD_INDICATEURS_OFF : x/y (+z) de la recherche et du
	-- dogme, production en réserve ; ui_avancement.lua, ui_debordement.lua), décochée par défaut,
	-- juste en dessous. Signaux d'équipe (BGD_TEAM_PINGS, proxy/src/mods/pings), décochée par
	-- défaut : l'hôte l'active. Merveilles et personnages disputés au passage de tour,
	-- victoire culturelle testée après le tour de tous (BGD_PRIORITES_TOUR, proxy/src/priorites.rs), décochée par défaut : elle change les règles.
	-- Durée minimale d'une guerre (BGD_DUREE_GUERRE, proxy/src/duree_guerre.rs) : la seule qui ne soit
	-- pas une case. `domaine` nomme sa liste de choix dans DomainValues, `choix` donne { valeur, tours }.
	-- La valeur est celle du paramètre DIPLOMACY_WAR_MIN_TURNS du jeu, avant sa mise à l'échelle par la
	-- vitesse de partie ; les tours affichés sont ceux de la vitesse en ligne (GameSpeed_Durations
	-- ONLINE_HALF, sinon valeur * 66 / 100, tronqué). 0 : ne rien changer, valeur du jeu ou d'un mod. Les
	-- mêmes valeurs sont dans proxy/src/duree_guerre_regle.rs, qui refuse les autres.
	-- Délégations des coéquipiers humains acceptées d'office (BGD_DELEGATIONS_EQUIPE,
	-- proxy/src/ui_delegations.lua), décochée par défaut : l'hôte l'active.
	local OPTIONS = {
		{
			id = "BGD_DEPART_SIMULTANE", nom = "No First/Last moves (BGE)", ordre = 43, defaut = 1,
			aide = "LOC_BGD_OPTION_PARTIE_AIDE",
		},
		{
			id = "BGD_INDICATEURS_OFF", nom = "Disable Advanced UI indicators (BGE)", ordre = 44, defaut = 0,
			aide = "LOC_BGD_OPTION_INDICATEURS_AIDE", sansPol = true,
		},
		{
			id = "BGD_TEAM_PINGS", nom = "LOC_BGD_PINGS_NAME", ordre = 45, defaut = 0,
			aide = "LOC_BGD_PINGS_HELP", avantPartie = true,
		},
		{
			id = "BGD_PRIORITES_TOUR", nom = "Fair Wonders & Great People (BGE)", ordre = 46, defaut = 0,
			aide = "LOC_BGD_OPTION_PRIORITES_AIDE", avantPartie = true,
		},
		{
			id = "BGD_DUREE_GUERRE", nom = "Minimum War Duration (BGE)", ordre = 47, defaut = 0,
			aide = "LOC_BGD_OPTION_GUERRE_AIDE", avantPartie = true,
			domaine = "BgdDureeGuerre", choix = { { 0 }, { 5, 5 }, { 10, 8 }, { 15, 10 }, { 19, 12 }, { 23, 15 }, { 30, 20 } },
		},
		{
			id = "BGD_DELEGATIONS_EQUIPE", nom = "LOC_BGD_OPTION_DELEGATIONS_NOM", ordre = 48, defaut = 0,
			aide = "LOC_BGD_OPTION_DELEGATIONS_AIDE", sansPol = true,
		},
	};

	-- =======================================================================
	-- Durée minimale d'une guerre selon le preset de Multiplayer Helper (MPH_PRESET).
	-- Pour changer celle d'un preset, il suffit de changer son nombre :
	--    0 : valeur du jeu ou du mod (BBG : 19, soit 12 tours en ligne)
	--    5 :  5 tours en vitesse en ligne        19 : 12 tours (BBG)
	--   10 :  8 tours (jeu de base)              23 : 15 tours
	--   15 : 10 tours                            30 : 20 tours
	-- Tout autre nombre est refusé (journal) et compte pour 0. Garder une ligne par preset, même à 0 :
	-- c'est elle qui remet la durée par défaut quand l'hôte passe d'un preset à un autre.
	-- Le choix que l'hôte fait dans le menu après avoir pris un preset n'est pas réécrasé.
	-- Un preset DÉJÀ choisi dans la configuration gardée par l'hôte n'applique pas un nombre changé ici
	-- depuis (mise à jour de BGE) : l'hôte doit reprendre le preset. Voulu : forcer la valeur
	-- effacerait un choix fait exprès dans le menu.
	-- =======================================================================
	local PRESETS_GUERRE = {
		[1] = 0,   -- Civilization World Cup
		[2] = 0,   -- CPL FFA
		[3] = 0,   -- Squadron CivFR
		[4] = 0,   -- CPL Premier League
		[5] = 0,   -- 1v1 Royal Rumble
		[6] = 0,   -- FFA CivFR
		[7] = 0,   -- CLC Chinese League Cup
		[8] = 0,   -- PPL Duel
		[9] = 0,   -- PPL Team
		[10] = 0,  -- CPL G.O.A.T
	};

	-- Un nombre entier, ou nil (clé absente, booléen, texte, nombre à virgule).
	local function Entier(v)
		local n = tonumber(v);
		if n == nil or n % 1 ~= 0 then return nil; end
		return n;
	end

	local function ChoixConnu(o, valeur)
		for _, c in ipairs(o.choix) do
			if c[1] == valeur then return true; end
		end
		return false;
	end

	local function Presente(id)
		local r = DB.ConfigurationQuery("SELECT ParameterId FROM Parameters WHERE ParameterId = ?1", id);
		return r ~= nil and #r > 0;
	end

	-- Lignes DomainValues d'une option à choix, avant son paramètre : SetupParameters.lua met un
	-- paramètre dont la liste est vide en erreur. La clé primaire de DomainValues comprend des colonnes
	-- NULL, donc n'empêche pas les doublons : seules les valeurs absentes sont ajoutées. Valeur écrite
	-- en littéral entier, comme DefaultValue et TargetValue : SetupParameters compare avec `==`, et la
	-- colonne sans type rendrait un texte pour '10'.
	local function AjouterChoix(o)
		local function Absentes()
			local vues, absentes = {}, {};
			for _, l in ipairs(DB.ConfigurationQuery("SELECT Value FROM DomainValues WHERE Domain = ?1", o.domaine) or {}) do
				local n = Entier(l.Value);
				if n ~= nil then vues[n] = true; end
			end
			for i, c in ipairs(o.choix) do
				if not vues[c[1]] then absentes[#absentes + 1] = { i, c }; end
			end
			return absentes;
		end
		local absentes = Absentes();
		if #absentes == 0 then return true; end
		for _, a in ipairs(absentes) do
			local valeur, tours = a[2][1], a[2][2];
			DB.ConfigurationQuery("INSERT INTO DomainValues (Domain, Value, Name, SortIndex) VALUES (?1, "
				.. string.format("%d", valeur) .. ", ?2, " .. string.format("%d", a[1]) .. ")", o.domaine,
				tours == nil and BGD_Txt("LOC_BGD_OPTION_GUERRE_DEFAUT") or BGD_Txt("LOC_BGD_OPTION_GUERRE_TOURS", tours));
		end
		QueryCache = {};
		return #Absentes() == 0;
	end

	-- `corps` une fois par état de la base (DB.ConfigurationChanges) : l'état retenu est celui d'APRÈS ses
	-- écritures, qui le changent. Retenu avant, il ne serait jamais retrouvé : tout serait refait et
	-- QueryCache vidé à chaque lecture des options. Retenu aussi après une erreur, rendue à l'appelant :
	-- pas de nouvel essai, donc pas de boucle, tant que la base ne change pas.
	local function UneFoisParEtat(corps)
		local vu = nil;
		return function()
			local etat = DB.ConfigurationChanges and DB.ConfigurationChanges();
			if etat ~= nil and etat == vu then return; end
			local ok, err = pcall(corps);
			vu = DB.ConfigurationChanges and DB.ConfigurationChanges();
			if not ok then
				if vu ~= etat then QueryCache = {}; end -- Interrompu après une écriture.
				error(err, 0);
			end
		end
	end

	local refusJournalise = false;
	local refusChoixJournalise = false;
	local function AjouterUne(o)
		local modifiable = o.avantPartie and 0 or 1;
		if o.choix ~= nil then
			local ok, complete = pcall(AjouterChoix, o);
			if not (ok and complete) then
				-- Sans sa liste complète, l'option n'est pas ajoutée ; les autres le sont.
				if not refusChoixJournalise then
					refusChoixJournalise = true;
					J(o.id .. " : choix refusés par la base, option absente" .. (ok and "" or " : " .. tostring(complete)));
				end
				return;
			end
		end
		if Presente(o.id) then
			-- Ligne écrite par une version précédente avec une autre valeur par défaut, dans une base pas
			-- encore reconstruite : on remet celle-ci.
			local r = DB.ConfigurationQuery("SELECT DefaultValue FROM Parameters WHERE ParameterId = ?1", o.id);
			if r ~= nil and r[1] ~= nil and tostring(r[1].DefaultValue) ~= tostring(o.defaut) then
				pcall(DB.ConfigurationQuery, "UPDATE Parameters SET DefaultValue = " .. o.defaut .. " WHERE ParameterId = ?1", o.id);
				QueryCache = {};
				if o.choix ~= nil then
					J(o.id .. " : valeur par défaut " .. string.format("%d", o.defaut));
				else
					J(o.id .. (o.defaut == 1 and " : cochée par défaut" or " : décochée par défaut"));
				end
			end
			-- Les bases déjà ouvertes peuvent encore porter l'ancien drapeau des signaux.
			local r = DB.ConfigurationQuery("SELECT ChangeableAfterGameStart FROM Parameters WHERE ParameterId = ?1", o.id);
			local v = r and r[1] and r[1].ChangeableAfterGameStart;
			-- DB.ConfigurationQuery peut rendre les colonnes BOOLEAN comme booléens Lua.
			if r ~= nil and r[1] ~= nil and (v == true or v == 1 or v == "1") ~= (modifiable == 1) then
				DB.ConfigurationQuery("UPDATE Parameters SET ChangeableAfterGameStart = " .. modifiable .. " WHERE ParameterId = ?1", o.id);
				QueryCache = {};
			end
			return;
		end
		local avant = DB.ConfigurationChanges and DB.ConfigurationChanges();
		DB.ConfigurationQuery("INSERT INTO Parameters (ParameterId, Name, Description, Domain, DefaultValue, "
			.. "ConfigurationGroup, ConfigurationId, GroupId, SupportsSinglePlayer, SupportsHotSeat, "
			.. "SupportsPlayByCloud, ChangeableAfterGameStart, SortIndex) "
			.. "VALUES (?1, ?2, ?3, '" .. (o.domaine or "bool") .. "', " .. o.defaut .. ", 'Game', ?1, 'GameOptions', 0, 0, 0, " .. modifiable .. ", ?4)",
			o.id, BGD_Txt(o.nom), BGD_Txt(o.aide), o.ordre);
		local ok = Presente(o.id);
		if ok then
			-- Le cache de CachedQuery ne voit pas forcément l'écriture : on le vide.
			QueryCache = {};
		end
		if ok or not refusJournalise then
			refusJournalise = refusJournalise or not ok;
			local diag = "";
			if avant ~= nil then
				-- Diagnostic du bouton Prêt grisé au chargement d'une partie (salon.lua).
				diag = " (base " .. tostring(avant) .. " -> " .. tostring(DB.ConfigurationChanges()) .. ", état "
					.. tostring(GameConfiguration and GameConfiguration.GetGameState and GameConfiguration.GetGameState()) .. ")";
			end
			J((ok and (o.id .. " ajoutée à Parameters") or "écriture refusée par DB.ConfigurationQuery, options absentes") .. diag);
		end
	end

	-- Bans de MPH : BAN_1 à BAN_10 (paramètres de partie cachés) valent LEADER_NONE par défaut, et le
	-- salon de MPH les y remet à chaque image (QuickRefresh, formats de ban 0 et 1). Mais leur domaine,
	-- la requête BansQuery, ne rend LEADER_NONE que par une ligne Players de domaine PLAYER_NONE
	-- qu'aucun mod ne fournit : à chaque rafraîchissement, l'hôte voit LEADER_NONE invalide, écrit le
	-- premier dirigeant de la liste à la place, et cette écriture relance un second rafraîchissement
	-- complet (~95 ms par clic dans le salon). Ajouter LEADER_NONE aux valeurs du domaine, comme MPH
	-- le voulait. Vérifié une fois par état de la base (DB.ConfigurationChanges).
	local bansVu = nil;
	local function AjouterBans()
		local etat = DB.ConfigurationChanges and DB.ConfigurationChanges();
		if etat ~= nil and etat == bansVu then return; end
		local function Fini()
			bansVu = DB.ConfigurationChanges and DB.ConfigurationChanges();
		end
		local q = DB.ConfigurationQuery("SELECT SQL FROM Queries WHERE QueryId = 'BansQuery'");
		if q == nil or q[1] == nil or not string.find(tostring(q[1].SQL), "PLAYER_NONE", 1, true) then return Fini(); end
		local function Present()
			local dv = DB.ConfigurationQuery("SELECT Value FROM DomainValues WHERE Domain = 'BansQuery' AND Value = 'LEADER_NONE'");
			local pl = DB.ConfigurationQuery("SELECT LeaderType FROM Players WHERE Domain = 'PLAYER_NONE' AND LeaderType = 'LEADER_NONE'");
			return (dv ~= nil and #dv > 0) or (pl ~= nil and #pl > 0);
		end
		if Present() then return Fini(); end
		pcall(DB.ConfigurationQuery, "INSERT INTO DomainValues (Domain, Value, Name, SortIndex) "
			.. "VALUES ('BansQuery', 'LEADER_NONE', 'LOC_LEADER_NONE_NAME', 0)");
		if Present() then
			QueryCache = {};
			J("bans : LEADER_NONE ajoutée aux valeurs de BansQuery");
		else
			J("bans : écriture refusée, LEADER_NONE absente de BansQuery");
		end
		Fini();
	end

	-- Presets PPL de Multiplayer Helper (MPH_PRESET 8 = PPL Duel, 9 = PPL Team ; configuration/Config.xml
	-- de MPH ; analyses/lobby/README.md, L2b). Seule compte la base de l'hôte : SetupParameters
	-- applique les ConfigurationUpdates chez celui qui écrit MPH_PRESET. Corrections :
	--   - PPL Team : taille de carte Small au lieu de Duel (lignes copiées du preset duel). Le nombre
	--     de cités-États suit le défaut de la taille, aussi quand l'hôte en change ensuite : le 12 que
	--     CheckPreset écrivait en dur est retiré (presets_mph.rs) ;
	--   - PPL Duel et Team : niveau de la mer bas ;
	--   - PPL Duel et Team : carte Pangée Ultime de BBM (pangaea_ultima.lua), si BBM la fournit ;
	--   - PPL Duel et Team : chaînes de montagnes (ridges) classiques au lieu de standard, si BBM est là ;
	--   - nom français de PPL Duel : « Duel PPL » au lieu de « PPL dû » (traduction de MPH). Le nom de
	--     la ligne du menu devient le texte lui-même : Locale.Lookup rend tel quel ce qui n'est pas une clé ;
	--   - PPL Duel et Team : Goody Huts de Sailor Cat à 175 %, sans expérience, technologie ni soins,
	--     si ce mod est actif.
	-- Les lignes ajoutées reprennent SourceGroup, SourceId et SourceValue d'une ligne de MPH, pour que
	-- la comparaison de Config_Write voie le même type de valeur. Vérifié une fois par état de la base,
	-- et rien n'est réécrit quand tout est en place : une écriture change l'état de la base, donc ferait
	-- refaire les vérifications des autres et viderait le cache des requêtes.
	local PPL = { "8", "9" };
	local PPL_AJOUTS = {
		-- Niveau de la mer bas (MPH : bas en duel, classique en équipe).
		{ groupe = "Map", id = "sea_level", valeur = "1" },
		{ groupe = "Map", id = "MAP_SCRIPT", valeur = "'pangaea_ultima.lua'",
			si = "SELECT File FROM Maps WHERE File = 'pangaea_ultima.lua' LIMIT 1" },
		-- RidgeDomain de BBM : 0 standard (MPH), 1 classique.
		{ groupe = "Map", id = "BBSRidge", valeur = "1", si = "SELECT ParameterId FROM Parameters WHERE ConfigurationId = 'BBSRidge' LIMIT 1" },
		{ groupe = "Game", id = "SAILORGC_FREQUENCY", valeur = "175", si = "SELECT ParameterId FROM Parameters WHERE ConfigurationId = 'SAILORGC_FREQUENCY' LIMIT 1" },
		{ groupe = "Game", id = "SAILORGC_EXPERIENCE", valeur = "0", si = "SELECT ParameterId FROM Parameters WHERE ConfigurationId = 'SAILORGC_EXPERIENCE' LIMIT 1" },
		{ groupe = "Game", id = "SAILORGC_TECH", valeur = "0", si = "SELECT ParameterId FROM Parameters WHERE ConfigurationId = 'SAILORGC_TECH' LIMIT 1" },
		{ groupe = "Game", id = "SAILORGC_HEAL", valeur = "0", si = "SELECT ParameterId FROM Parameters WHERE ConfigurationId = 'SAILORGC_HEAL' LIMIT 1" },
	};
	local CorrigerPresetsPPL = UneFoisParEtat(function()
		local function Existe(sql, ...)
			local r = DB.ConfigurationQuery(sql, ...);
			return r ~= nil and r[1] ~= nil;
		end
		-- Lignes de MPH repérées par leur taille de carte : sans elles (MPH absent, autre version),
		-- rien n'est ajouté.
		local LIGNE_MPH = "SourceId = 'MPH_PRESET' AND CAST(SourceValue AS TEXT) = ?1";
		local faits = {};
		local langue = Locale and Locale.GetCurrentLanguage and Locale.GetCurrentLanguage();
		if langue ~= nil and string.sub(tostring(langue.Type), 1, 2) == "fr"
			and Existe("SELECT Name FROM DomainValues WHERE Domain = 'MphPreset' AND CAST(Value AS TEXT) = '8' AND Name = 'MPH_PRESET_PPL_DUEL_NAME' LIMIT 1") then
			DB.ConfigurationQuery("UPDATE DomainValues SET Name = 'Duel PPL' WHERE Domain = 'MphPreset' AND CAST(Value AS TEXT) = '8' AND Name = 'MPH_PRESET_PPL_DUEL_NAME'");
			table.insert(faits, "nom Duel PPL");
		end
		for _, preset in ipairs(PPL) do
			if Existe("SELECT TargetId FROM ConfigurationUpdates WHERE " .. LIGNE_MPH .. " AND TargetId = 'MAP_SIZE' LIMIT 1", preset) then
				if preset == "9" and Existe("SELECT TargetId FROM ConfigurationUpdates WHERE " .. LIGNE_MPH
					.. " AND TargetId = 'MAP_SIZE' AND TargetValue = 'MAPSIZE_DUEL' LIMIT 1", preset) then
					DB.ConfigurationQuery("UPDATE ConfigurationUpdates SET TargetValue = 'MAPSIZE_SMALL' WHERE " .. LIGNE_MPH
						.. " AND TargetId = 'MAP_SIZE' AND TargetValue = 'MAPSIZE_DUEL'", preset);
					table.insert(faits, "PPL Team en Small");
				end
				for _, a in ipairs(PPL_AJOUTS) do
					if a.si == nil or Existe(a.si) then
						local cible = LIGNE_MPH .. " AND TargetGroup = ?2 AND TargetId = ?3";
						if Existe("SELECT TargetId FROM ConfigurationUpdates WHERE " .. cible .. " LIMIT 1", preset, a.groupe, a.id) then
							if Existe("SELECT TargetId FROM ConfigurationUpdates WHERE " .. cible .. " AND (TargetValue IS NOT " .. a.valeur
								.. " OR Hash <> 0) LIMIT 1", preset, a.groupe, a.id) then
								DB.ConfigurationQuery("UPDATE ConfigurationUpdates SET TargetValue = " .. a.valeur .. ", Hash = 0 WHERE " .. cible,
									preset, a.groupe, a.id);
								table.insert(faits, preset .. ":" .. a.id);
							end
						else
							DB.ConfigurationQuery("INSERT INTO ConfigurationUpdates (SourceGroup, SourceId, SourceValue, TargetGroup, "
								.. "TargetId, TargetValue, Hash, Static) SELECT SourceGroup, SourceId, SourceValue, ?2, ?3, "
								.. a.valeur .. ", 0, 0 FROM ConfigurationUpdates WHERE " .. LIGNE_MPH .. " AND TargetId = 'MAP_SIZE' LIMIT 1",
								preset, a.groupe, a.id);
							table.insert(faits, preset .. ":" .. a.id);
						end
					end
				end
			end
		end
		if #faits > 0 then
			QueryCache = {};
			J("presets PPL de MPH corrigés (" .. table.concat(faits, ", ") .. ")");
		end
	end);

	-- Une ligne ConfigurationUpdates par preset de PRESETS_GUERRE : SetupParameters.lua (Config_Write)
	-- écrit alors BGD_DUREE_GUERRE chez l'hôte au moment où il écrit MPH_PRESET, et seulement là : un
	-- choix fait ensuite dans le menu reste, sauf si l'hôte reprend un preset. Pas de ligne pour
	-- « aucun » (0) : MPH n'en a pas non plus, il laisse les réglages comme ils sont.
	-- SourceGroup, SourceId et SourceValue sont repris d'une ligne de MPH du même preset, n'importe
	-- laquelle, pour que la comparaison voie le même type de valeur ; preset sans ligne (MPH absent ou
	-- autre version) : rien. Rien n'est écrit quand tout est déjà en place, comme pour les presets PPL.
	local presetsRefuses = {};
	local AjouterPresetsGuerre = UneFoisParEtat(function()
		local o;
		for _, x in ipairs(OPTIONS) do
			if x.id == "BGD_DUREE_GUERRE" then o = x; end
		end
		if o == nil or not Presente(o.id) then return; end
		local LIGNE = "SourceId = 'MPH_PRESET' AND CAST(SourceValue AS TEXT) = ?1";
		local NOTRE_LIGNE = LIGNE .. " AND TargetGroup = 'Game' AND TargetId = 'BGD_DUREE_GUERRE'";
		local ecrites = 0;
		for preset, valeur in ipairs(PRESETS_GUERRE) do
			if not ChoixConnu(o, valeur) then
				if not presetsRefuses[preset] then
					presetsRefuses[preset] = true;
					J("preset " .. preset .. " : durée de guerre " .. tostring(valeur) .. " inconnue, valeur par défaut");
				end
				valeur = 0;
			end
			local cle, texte = string.format("%d", preset), string.format("%d", valeur);
			local r = DB.ConfigurationQuery("SELECT TargetValue FROM ConfigurationUpdates WHERE " .. NOTRE_LIGNE .. " LIMIT 1", cle);
			if r ~= nil and r[1] ~= nil then
				if Entier(r[1].TargetValue) ~= valeur then
					DB.ConfigurationQuery("UPDATE ConfigurationUpdates SET TargetValue = " .. texte .. " WHERE " .. NOTRE_LIGNE, cle);
					ecrites = ecrites + 1;
				end
			else
				r = DB.ConfigurationQuery("SELECT TargetId FROM ConfigurationUpdates WHERE " .. LIGNE .. " LIMIT 1", cle);
				if r ~= nil and r[1] ~= nil then
					DB.ConfigurationQuery("INSERT INTO ConfigurationUpdates (SourceGroup, SourceId, SourceValue, TargetGroup, "
						.. "TargetId, TargetValue, Hash, Static) SELECT SourceGroup, SourceId, SourceValue, 'Game', 'BGD_DUREE_GUERRE', "
						.. texte .. ", 0, 0 FROM ConfigurationUpdates WHERE " .. LIGNE .. " LIMIT 1", cle);
					ecrites = ecrites + 1;
				end
			end
		end
		if ecrites > 0 then
			QueryCache = {};
			J("durée de guerre : " .. ecrites .. " preset(s) de MPH réglé(s)");
		end
	end);

	local function Ajouter()
		for _, o in ipairs(OPTIONS) do
			AjouterUne(o);
		end
		-- Dans n'importe quel ordre : chacune relit la base quand une autre l'a changée, et n'écrit que ce
		-- qui manque. À la lecture suivante, plus aucune écriture.
		pcall(AjouterBans);
		local ok, err = pcall(AjouterPresetsGuerre);
		if not ok then
			J("durée de guerre, presets : " .. tostring(err));
		end
		ok, err = pcall(CorrigerPresetsPPL);
		if not ok then
			J("presets PPL : " .. tostring(err));
		end
	end

	-- Options grisées chez un hôte dont BetterGameExperience est désactivé (actif=off, ou proxy de
	-- GameCore absent) : elles n'auraient pas d'effet chez lui, et il ne doit pas les régler pour les
	-- autres. Les clients ne peuvent de toute façon pas changer une option de partie (règle du jeu).
	-- La valeur reste celle de la config de partie. Native absente (ancien proxy) : rien ne change.
	local NOTRE = {};
	for _, o in ipairs(OPTIONS) do
		NOTRE[o.id] = o;
	end

	-- Disponibilité pour l'hôte, sans écrire ni le choix ni le verdict. Avant de créer le salon,
	-- il peut préparer ses choix. Dans le salon, le verdict doit être acquis et les annonces de
	-- tous les participants encore valides. Pour activer les signaux, vérifier les observateurs
	-- même quand l'option est décochée (le verdict ordinaire ne les inclut pas encore).
	function SetupParameters.BGD_PolDisponible(observateurs)
		if Network == nil or not Network.IsInSession() then return true; end
		if Civ6Proxy_PolActifs == nil or Civ6Proxy_PolActifs() ~= 1 or Civ6Proxy_Version == nil then return false; end
		local version = Civ6Proxy_Version();
		local hote = Network.GetGameHostPlayerID();
		-- Format et règle de salon.lua (BGD_LireAnnonce, BGD_AnnonceDe, BGD_AutresHumains) : changer
		-- les deux ensemble. Une annonce compte si son identité est celle de l'occupant actuel de
		-- l'emplacement (un swap laisse l'annonce sur l'emplacement) ; sans identité, si son jeton
		-- personnel n'est sur aucun autre emplacement.
		local function Brute(id)
			local pc = PlayerConfigurations[id];
			local v = pc and pc:GetValue("BGD_VERSION");
			if type(v) ~= "string" then return nil; end
			return string.match(v, "^([^@#:]*)@([^@#:]*)#([^@#:,]+)$");
		end
		local function Identite(id)
			local pc = PlayerConfigurations[id];
			if pc == nil then return ""; end
			local nom = pc:GetValue("NETWORK_NAME");
			local ident = type(nom) == "string" and string.match(nom, "@(%w+)$") or nil;
			if ident == nil and pc.GetNetworkIdentifer ~= nil then
				local ok, v = pcall(pc.GetNetworkIdentifer, pc);
				ident = ok and v ~= nil and tostring(v) or nil;
			end
			return string.sub(string.gsub(ident or "", "[^%w]", ""), 1, 32);
		end
		local occurrences = {};
		for _, id in ipairs(GameConfiguration.GetMultiplayerPlayerIDs()) do
			local _, _, perso = Brute(id);
			if perso ~= nil then occurrences[perso] = (occurrences[perso] or 0) + 1; end
		end
		local function Annonce(id)
			local v, j, perso = Brute(id);
			if v == nil then return nil; end
			local ident = string.match(perso, "~(%w*)$");
			if ident ~= nil and ident ~= Identite(id) then return nil; end
			if (ident == nil or ident == "") and occurrences[perso] > 1 then return nil; end
			return v, j;
		end
		local vh, jeton = Brute(hote);
		if version == nil or vh ~= version or jeton == nil or jeton == "" then return false; end
		for _, id in ipairs(GameConfiguration.GetMultiplayerPlayerIDs()) do
			local pc = PlayerConfigurations[id];
			if id ~= hote and pc ~= nil and Network.IsPlayerConnected(id)
				and ((pc:IsHuman() and pc:GetSlotStatus() == SlotStatus.SS_TAKEN)
					or (observateurs and pc:GetSlotStatus() == SlotStatus.SS_OBSERVER)) then
				local v, j = Annonce(id);
				if v ~= version or j ~= jeton then return false; end
			end
		end
		return true;
	end

	local griseesJournal = nil;
	local enabledBase = SetupParameters.Parameter_GetEnabled;
	if enabledBase ~= nil then
		SetupParameters.Parameter_GetEnabled = function(self, parameter, ...)
			local enabled = enabledBase(self, parameter, ...);
			local o = parameter and NOTRE[parameter.ParameterId];
			if not enabled or o == nil then return enabled; end
			-- Aussi vérifier ici : un paramètre déjà en cache peut porter l'ancien drapeau.
			if o.avantPartie and GameConfiguration ~= nil and GameStateTypes ~= nil
				and GameConfiguration.GetGameState() ~= GameStateTypes.GAMESTATE_PREGAME then return false; end
			if Civ6Proxy_Actif ~= nil then
				local ok, actif = pcall(Civ6Proxy_Actif);
				local grisee = ok and actif == 0;
				if grisee ~= griseesJournal then
					griseesJournal = grisee;
					J(grisee and "BetterGameExperience désactivé : options de partie BGE grisées"
						or "BetterGameExperience actif : options de partie BGE modifiables");
				end
				if grisee then
					return false;
				end
			end
			if not o.sansPol then
				local ok, disponible = pcall(SetupParameters.BGD_PolDisponible, o.id == "BGD_TEAM_PINGS");
				if not ok or not disponible then
					-- Un choix conservé (préréglage, ou joueur incompatible arrivé ensuite) peut être
					-- décoché, jamais recoché. Sinon les signaux cochés bloqueraient les autres POL
					-- avec un observateur incompatible, sans moyen de les couper.
					local v = GameConfiguration.GetValue(o.id);
					if o.choix ~= nil then
						-- Un menu n'a pas de « décocher » : il reste ouvert tant que la valeur n'est pas
						-- celle par défaut, et Parameter_FilterValues, plus bas, n'y laisse que le retour
						-- à la valeur par défaut.
						local n = Entier(v);
						return n ~= nil and n ~= o.defaut;
					end
					return v == true or v == 1;
				end
			end
			return enabled;
		end
	end

	-- Menu d'une option à choix sans les correctifs POL : la valeur par défaut et la valeur en place,
	-- rien d'autre. Laissé entier, il permettrait de choisir une durée que personne n'appliquerait ;
	-- la valeur en place doit y rester, sinon SetupParameters la croirait invalide et l'hôte la
	-- remplacerait de lui-même par le défaut dès qu'un joueur sans BGE passe dans le salon. Liste neuve :
	-- celle reçue est gardée en cache par SetupParameters.
	local filtreBase = SetupParameters.Parameter_FilterValues;
	if filtreBase ~= nil then
		SetupParameters.Parameter_FilterValues = function(self, parameter, values, ...)
			values = filtreBase(self, parameter, values, ...);
			local o = parameter and NOTRE[parameter.ParameterId];
			if o == nil or o.choix == nil or values == nil then return values; end
			local ok, filtrees = pcall(function()
				-- Une erreur vaut « indisponibles », comme dans Parameter_GetEnabled.
				local lu, disponible = pcall(SetupParameters.BGD_PolDisponible, false);
				if lu and disponible then return values; end
				local v = GameConfiguration.GetValue(o.id);
				local n = Entier(v);
				if n == nil or n == o.defaut then return values; end
				local t = {};
				for _, c in ipairs(values) do
					if c.Value == o.defaut or c.Value == n then t[#t + 1] = c; end
				end
				return #t > 1 and t or values;
			end);
			return ok and filtrees or values;
		end
	end

	-- Clé absente de la configuration (sauvegarde ou hôte d'une version sans l'option) ou valeur
	-- inconnue, chez une machine qui ne peut pas écrire (client, partie chargée) : SetupParameters met un
	-- paramètre à liste en erreur, menu vide, alors qu'une case se lit décochée. Rien n'est appliqué
	-- dans ces deux cas : on montre la valeur par défaut, sans rien écrire.
	local lectureBase = SetupParameters.Parameter_SyncConfigurationValues;
	if lectureBase ~= nil then
		SetupParameters.Parameter_SyncConfigurationValues = function(self, parameter, ...)
			local ecrire = lectureBase(self, parameter, ...);
			local o = parameter and NOTRE[parameter.ParameterId];
			if o ~= nil and o.choix ~= nil and parameter.Value == nil and parameter.Values ~= nil then
				for _, c in ipairs(parameter.Values) do
					if c.Value == o.defaut then
						parameter.Value = c;
						parameter.Error = nil;
						break;
					end
				end
			end
			return ecrire;
		end
	end

	local journalise = false;
	local base = SetupParameters.Data_DiscoverParameters;
	SetupParameters.Data_DiscoverParameters = function(self, ...)
		local ok, err = pcall(Ajouter);
		if not ok and not journalise then
			journalise = true;
			J("erreur : " .. tostring(err));
		end
		return base(self, ...);
	end
end);
if not BGD_OptionOk then
	print("BGD option echec " .. tostring(BGD_OptionErr));
	if Civ6Proxy_Journal ~= nil then
		Civ6Proxy_Journal("option : erreur au chargement : " .. tostring(BGD_OptionErr));
	end
end
end
