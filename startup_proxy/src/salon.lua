-- ===========================================================================
-- BetterGameDLLs : annonce de version dans le salon multijoueur, ajoutée à la fin de
-- StagingRoom.lua (ou de son remplaçant, celui de MPH par exemple) par le proxy de démarrage
-- (startup_proxy/src/salon.rs). Fonctions natives posées par le proxy :
--   Civ6Proxy_Version()                -> version de BetterGameDLLs (proxy/src/version.rs) ; ou nil
--                                         et la raison, si cette machine n'appliquerait pas les
--                                         correctifs POL : elle ne s'annonce pas
--   Civ6Proxy_Jeton()                  -> une chaîne neuve à chaque appel
--   Civ6Proxy_Journal(texte)           -> écrit dans RolloverProxy.log
--   Civ6Proxy_FixerPol(actif, raison)  -> état lu par le proxy de GameCore (1 ou 0) : 0 à chaque
--                                         ouverture du salon, puis notre conclusion du verdict
--   Civ6Proxy_FixerDeparts(actif, raison) -> the same for the drop protection (see below)
--   Civ6Proxy_PrioritesTour(actif)     -> option de partie BGD_PRIORITES_TOUR, lue par le proxy de
--                                         GameCore : 0 à chaque ouverture du salon, sa valeur au
--                                         chargement de la partie (chargement.lua)
--   Civ6Proxy_DureeGuerre(valeur)      -> option de partie BGD_DUREE_GUERRE, un entier en texte, aux
--                                         mêmes moments ("0" : ne rien changer)
--   Civ6Proxy_NiveauDeparts()          -> this proxy's drop protection level (version.rs)
--   Civ6Proxy_NiveauSynchro()          -> this proxy's sync level (synchro_commune.rs), nil without one
--   Civ6Proxy_FixerSynchro(joueur)     -> the host if it has our sync level: -1 at each lobby opening,
--                                         partie.lua sets it in game
--   Civ6Proxy_SynchroCompacteProtocole() -> the compact sync protocol (synchro_compacte.rs), 0 when
--                                         its hooks are not in: published apart from the version
--   Civ6Proxy_PolBits()                -> les bits des correctifs POL de ce portage (version.rs,
--                                         POL_BITS, voir plus bas) ; absente sur un Mac qui
--                                         n'en pose aucun
--   Civ6Proxy_FixerPolBits(bits, raison) -> bits lus par le proxy de GameCore avec l'état POL
--   Civ6Proxy_VersionInstallee()       -> version de ce proxy, même s'il est désactivé (BGE Check)
--   Civ6Proxy_ExeInconnu()             -> 1 if the game version has no address table: the fixes
--                                         are not installed, said to everyone on arrival
--   Civ6Proxy_RemapOublier()           -> drops a remap request of a game that is gone
--                                         (startup_proxy/src/remap.rs), at each lobby opening
--
-- Les configurations de joueur sont enregistrées avec la partie : une sauvegarde rechargée rapporte
-- les annonces et le verdict d'une session précédente, peut-être chez des joueurs qui n'ont plus le
-- proxy. D'où deux jetons, tirés à chaque ouverture du salon (et à chaque migration d'hôte) :
-- - chaque joueur écrit dans sa configuration BGD_VERSION = "<version>@<jeton de l'hôte>#<son
--   jeton>~<son identité>". Une annonce qui ne porte pas le jeton actuel de l'hôte ne compte pas ;
-- - l'identité est l'identifiant Steam du joueur (BGD_Identite). Elle compte parce qu'un swap
--   d'emplacements n'échange que le nom réseau et l'état « prêt » : l'emplacement garde ses autres
--   valeurs, annonce comprise (analyses/lobby/README.md). Sans elle, un joueur sans le proxy qui
--   prend l'emplacement d'un joueur équipé hérite de son annonce, valide pour ce salon (rapport
--   BGE-141E15). Une annonce dont l'identité n'est pas celle de l'occupant actuel ne compte pas, ni
--   un jeton personnel présent sur deux emplacements (complément, quand l'identité manque) ;
-- - l'hôte tient à jour BGD_VERDICT = "<version>@<son jeton>:<1|0>:<jetons des joueurs vus>" : 1 si
--   tous les humains connectés annoncent sa version avec son jeton ; les jetons de tous ceux dont il
--   a reçu une annonce de ce salon, quelle que soit leur version. Un client ne croit le verdict que
--   s'il y trouve son propre jeton du moment : un verdict sorti d'une sauvegarde ne peut pas le
--   contenir.
-- Ce verdict est le seul qui compte, le même pour toutes les machines : il active les correctifs
-- POL (« proxy-only lobbies »), ceux qui changent la simulation et désynchroniseraient un joueur
-- sans le proxy (BGD_PolActifs). Les autres correctifs n'en dépendent pas.
-- The drop protection (a player who leaves keeps a human slot, the host ends its turns) also changes
-- the simulation, but it can apply between different versions: each machine writes its level next
-- to its announcement, BGD_DEPARTS = "<level>#<its personal token>", which only counts with a valid
-- announcement of that same token. The host keeps BGD_VERDICT_DEPARTS = "<its level>@<its
-- token>:<1|0>": 1 if every connected human announces its level with its token, whatever their
-- version. A machine of that level turns the protection on if the host's token list (BGD_VERDICT)
-- has its token, as for POL (BGD_DepartsActifs). With POL on, it is on.
-- Building missing objects in place and comparing city loyalty (synchro_commune.rs) do not change the
-- simulation and need no verdict: each machine writes its level the same way,
-- BGD_SYNCHRO = "<level>#<its personal token>", and in game a client turns them on when the host
-- announces its level (partie.lua). The other players don't matter.
-- Les correctifs POL que tous les portages n'ont pas ont un bit chacun (proxy/src/version.rs ; le Mac
-- a ceux de ses portages, à l'essai : startup_proxy/src/macos_pol.rs). Chaque machine écrit à côté de
-- son annonce BGD_POL_BITS = "<ses bits>#<son jeton personnel>" ; une machine sans Civ6Proxy_PolBits
-- (un Mac qui n'en pose aucun) n'en écrit pas, et efface celle d'une session précédente. L'hôte
-- tient BGD_VERDICT_POL_BITS = "<bits>@<son jeton>" : ses bits que chaque humain connecté annonce
-- aussi, avec une annonce valide de ce salon. Un tel correctif ne s'applique qu'avec les correctifs
-- POL et son bit dans ce verdict (BGD_PolBitsActifs) : avec un Mac dans le salon, ceux qu'il n'a pas
-- sont coupés pour tous, les autres correctifs POL restant actifs. Les verdicts ne sont qu'à l'hôte :
-- un client efface ceux restés dans son emplacement (un swap garde les valeurs de l'emplacement),
-- qu'une migration d'hôte en partie prendrait pour les siens (partie.lua).
-- Au démarrage du compte à rebours de lancement, un message dans le chat, pour tous, commençant
-- par « BGD - » :
-- - l'hôte : en rouge les joueurs sans le proxy ou d'une autre version, sinon en vert la
--   confirmation ;
-- - si l'hôte n'a pas reçu notre annonce (il n'a pas le proxy, ou pas une version compatible), le
--   premier client équipé, par ordre d'identifiant, le dit en rouge. Un client « équipé » est un
--   client dont l'annonce a changé depuis l'ouverture du salon : une annonce restée d'une
--   sauvegarde ne change pas. Un client arrivé après l'annonce d'un autre ne la voit pas changer :
--   tous deux peuvent alors écrire, le même message. Il n'en manque jamais.
-- À l'ouverture du salon (pas à une migration d'hôte), une machine équipée et active dit à tous,
-- en vert, qu'elle a BetterGameExperience et sa version exacte (« BGE - Bob has BetterGameExperience
-- 0.9.0 enabled. »), une demi-seconde après l'ouverture (premier tic du minuteur, voir plus bas).
-- Une seule fois par session réseau (Network.GetSessionID, comme StagingRoom.lua pour son « fresh
-- session ») : le salon se rouvre dans la même session (l'hôte à la création, un joueur qui revient)
-- sans redire bonjour.
-- Le BGE Check : un bouton de l'hôte, placé comme le « MOD CHECK » de MPH mais à gauche (symétrique
-- par rapport au centre de l'écran), demande à chaque humain connecté sa version par un message
-- privé caché « .bgd_check <jeton> ». Le bloc de chaque machine équipée répond, même désactivée, par
-- « .bgd_version <jeton> <version installée> <1|0> » (1 : BetterGameExperience actif). Quand tous ont
-- répondu, ou au bout de BGD_CHECK_DELAI tics, l'hôte écrit le bilan à tous. Les messages « .bgd_ »
-- ne s'affichent pas chez qui a BetterGameExperience (enveloppe d'OnChat). Le proxy a ajouté au XML du
-- salon le bouton (BGD_CheckButton) et un minuteur (BGD_SalonMinuteur, environ 0,5 s) ; sans eux,
-- l'annonce part tout de suite et le bouton n'existe pas.
-- At the countdown, a line that depends on a message possibly still on its way (the host does not
-- see us yet, or misses an announcement) is said BGD_AVIS_TICS timer ticks later, if still true. A
-- player joining a game in progress says nothing about the host: that game's state is decided.
-- After the countdown and until the game is loaded, a hidden lobby still follows the host's
-- verdict, towards "on" only.
-- Two machines that believe they hold the same slot overwrite each other's announcement without end,
-- and the others follow: every machine limits its own broadcasts (BGD.DEBIT_*, below). What is not
-- sent at once goes out in one broadcast when a credit comes back.
-- Les messages partent en anglais (BGD_TxtAnglais), lisibles par ceux qui n'ont pas BetterGameDLLs ;
-- chaque machine équipée les affiche dans sa langue (BGD_TxtChat, enveloppe d'OnChat en fin de bloc).
-- On ne s'appuie que sur les événements du jeu et sur StartLaunchCountdown, présents dans
-- StagingRoom.lua et dans ses remplaçants connus. Une erreur ici est journalisée, jamais propagée.
-- ===========================================================================

local BGD_CLE_VERSION = "BGD_VERSION";
local BGD_CLE_VERDICT = "BGD_VERDICT";
local BGD_CLE_MEDIAS = "BGD_MEDIAS";
local BGD_CLE_DEPARTS = "BGD_DEPARTS";
local BGD_CLE_VERDICT_DEPARTS = "BGD_VERDICT_DEPARTS";
local BGD_CLE_SYNCHRO = "BGD_SYNCHRO";
local BGD_CLE_COMPACTE = "BGD_SYNCHRO_COMPACTE";
local BGD_CLE_POL_BITS = "BGD_POL_BITS";
local BGD_CLE_VERDICT_POL_BITS = "BGD_VERDICT_POL_BITS";

local BGD = {
	version = nil,     -- notre version, nil si cette machine n'appliquerait pas les correctifs POL
	raison = nil,      -- pourquoi, dans ce cas
	niveau = nil,      -- our drop protection level ("1"...), nil without a version
	bits = nil,        -- les bits des correctifs POL de ce portage, nil sans version ou sans eux
	                   -- (un Mac qui n'en pose aucun)
	jeton = nil,       -- hôte : son jeton de cette ouverture du salon
	perso = nil,       -- notre jeton de cette ouverture du salon, avec notre identité
	persoJeton = nil,  -- sa partie tirée au hasard
	instantane = {},   -- annonces de chaque joueur à l'ouverture du salon
	message = nil,     -- dernier message envoyé dans le chat
	ouvert = false,    -- salon ouvert : de l'ouverture au chargement de la partie (ou au départ)
	annonce = false,   -- annonce « BetterGameExperience activé » à envoyer au prochain tic
	session = nil,     -- session réseau de la dernière annonce envoyée
	check = nil,       -- hôte : BGE Check en cours { jeton, ordre, attendus, reponses, tics }
	avis = nil,        -- timer ticks left before the countdown line is said
};
local BGD_AVIS_TICS = 4;

-- Broadcast throttle: a bucket of credits, one per broadcast, one back every `debitTics` timer ticks.
-- That interval doubles each time the bucket runs empty, and is back to its minimum once it is full.
-- Without the timer nothing would refill it: no throttle.
BGD.DEBIT_CAPACITE = 10;
BGD.DEBIT_TICS = 4;       -- about 2 s
BGD.DEBIT_TICS_MAX = 32;

function BGD.DebitOuverture()
	BGD.credits = BGD.DEBIT_CAPACITE;
	BGD.debitTics = BGD.DEBIT_TICS;
	BGD.debitAttente = 0;
	BGD.aDiffuser = false;  -- values written here, not broadcast yet
end
BGD.DebitOuverture();

local BGD_CHECK_DEMANDE = ".bgd_check ";
local BGD_CHECK_REPONSE = ".bgd_version ";
local BGD_CHECK_DELAI = 12;  -- tics du minuteur (environ 6 s) avant le bilan sans toutes les réponses

local function BGD_Journal(texte)
	if Civ6Proxy_Journal ~= nil then
		Civ6Proxy_Journal("salon : " .. texte);
	end
end

-- Salon ouvert d'une partie en réseau en direct : ni hotseat, ni PlayByCloud, où les joueurs
-- n'ouvrent pas le salon ensemble et ne peuvent donc pas partager un jeton. Une fois la partie
-- chargée, le salon se tait : le contexte reste chargé et reçoit encore les événements, et un
-- bilan en pleine partie couperait les correctifs POL sur une seule machine. QueuePopup affiche le
-- salon en différé : ContextPtr:IsHidden() ne dit pas s'il est ouvert.
local function BGD_Concerne()
	return BGD.ouvert and BGD.version ~= nil
		and GameConfiguration.IsNetworkMultiplayer()
		and not GameConfiguration.IsHotseat()
		and not GameConfiguration.IsPlayByCloud();
end

-- Annonce "<version>@<jeton de l'hôte>#<jeton du joueur>" -> les trois ; nil si la valeur manque
-- ou n'a pas cette forme. Le jeton du joueur porte son identité : "<jeton>~<identité>" (une
-- annonce d'une version précédente n'en a pas). Mêmes lecture et règle dans option_partie.lua
-- (SetupParameters.BGD_PolDisponible), partie.lua, proxy/src/ui_depart.lua et
-- proxy/src/mods/pings/common.lua : changer le format partout.
local function BGD_LireAnnonce(valeur)
	if type(valeur) ~= "string" then return nil; end
	return string.match(valeur, "^([^@#:]*)@([^@#:]*)#([^@#:,]*)$");
end

-- Identité de l'occupant actuel de l'emplacement : l'identifiant Steam qui suit le nom réseau
-- (NETWORK_NAME = "<nom>@<identifiant>", échangé avec le joueur par un swap), sinon
-- GetNetworkIdentifer ; "" si aucun (partie en réseau local, par exemple).
local function BGD_Identite(id)
	local cfg = PlayerConfigurations[id];
	if cfg == nil then return ""; end
	local nom = cfg:GetValue("NETWORK_NAME");
	local ident = type(nom) == "string" and string.match(nom, "@(%w+)$") or nil;
	if ident == nil and cfg.GetNetworkIdentifer ~= nil then
		local ok, v = pcall(cfg.GetNetworkIdentifer, cfg);
		ident = ok and v ~= nil and tostring(v) or nil;
	end
	return string.sub(string.gsub(ident or "", "[^%w]", ""), 1, 32);
end

-- Nombre d'emplacements qui annoncent chaque jeton personnel.
local function BGD_Occurrences()
	local n = {};
	for _, id in ipairs(GameConfiguration.GetMultiplayerPlayerIDs()) do
		local cfg = PlayerConfigurations[id];
		local _, _, perso = BGD_LireAnnonce(cfg and cfg:GetValue(BGD_CLE_VERSION));
		if perso ~= nil and perso ~= "" then n[perso] = (n[perso] or 0) + 1; end
	end
	return n;
end

-- L'annonce de l'emplacement `id`, si elle est de son occupant actuel, sinon nil (restée d'un autre
-- joueur après un swap ou un départ) :
-- - une identité non vide doit être celle de l'occupant, et suffit : le vrai propriétaire d'une
--   annonce recopiée sur un autre emplacement reste compté ;
-- - sans identité (réseau local, ou annonce d'une version précédente), si `occurrences` est
--   donné, le jeton personnel ne doit être sur aucun autre emplacement.
local function BGD_AnnonceDe(id, occurrences)
	local cfg = PlayerConfigurations[id];
	local version, jeton, perso = BGD_LireAnnonce(cfg and cfg:GetValue(BGD_CLE_VERSION));
	if version == nil then return nil; end
	local ident = string.match(perso, "~(%w*)$");
	if ident ~= nil and ident ~= BGD_Identite(id) then return nil; end
	if (ident == nil or ident == "") and occurrences ~= nil and (occurrences[perso] or 0) > 1 then return nil; end
	return version, jeton, perso;
end

-- Verdict "<version>@<jeton de l'hôte>:<1|0>:<jetons>" -> version, jeton de l'hôte, actif
-- (booléen), table des jetons ; nil si la valeur manque ou n'a pas cette forme.
local function BGD_LireVerdict(valeur)
	if type(valeur) ~= "string" then return nil; end
	local version, jeton, actif, liste = string.match(valeur, "^([^@#:]*)@([^@#:]*):([01]):(.*)$");
	if version == nil then return nil; end
	local jetons = {};
	for j in string.gmatch(liste, "[^,]+") do jetons[j] = true; end
	return version, jeton, actif == "1", jetons;
end

local function BGD_Valeur(id, cle)
	local cfg = PlayerConfigurations[id];
	return cfg and cfg:GetValue(cle);
end

-- Drop protection level of slot `id`, with its announcement's host token and personal token: nil
-- without a valid announcement (BGD_AnnonceDe), or a level written with another personal token.
local function BGD_NiveauDe(id, occurrences)
	local version, jeton, perso = BGD_AnnonceDe(id, occurrences);
	if version == nil then return nil; end
	local niveau, p = string.match(tostring((BGD_Valeur(id, BGD_CLE_DEPARTS))), "^(%d+)#([^@#:,]*)$");
	if niveau == nil or p ~= perso then return nil; end
	return niveau, jeton, perso;
end

-- Drop protection verdict "<level>@<host token>:<1|0>" -> level, host token, on (boolean); nil if
-- the value is missing or malformed.
local function BGD_LireVerdictDeparts(valeur)
	if type(valeur) ~= "string" then return nil; end
	local niveau, jeton, actif = string.match(valeur, "^(%d+)@([^@#:]*):([01])$");
	if niveau == nil then return nil; end
	return niveau, jeton, actif == "1";
end

local function BGD_FixerDeparts(actif, raison)
	if Civ6Proxy_FixerDeparts ~= nil then
		Civ6Proxy_FixerDeparts(actif, raison);
	end
end

local function BGD_JetonDeLHote()
	if Network.IsGameHost() then
		if BGD.jeton == nil then
			BGD.jeton = Civ6Proxy_Jeton();
		end
		return BGD.jeton;
	end
	local _, jeton = BGD_LireAnnonce(BGD_Valeur(Network.GetGameHostPlayerID(), BGD_CLE_VERSION));
	return jeton or "";
end

-- Les autres humains connectés, dans l'ordre des identifiants.
local function BGD_AutresHumains()
	local pings = GameConfiguration.GetValue("BGD_TEAM_PINGS");
	local avecObservateurs = pings == true or pings == 1;
	local localID = Network.GetLocalPlayerID();
	local ids = {};
	for _, id in ipairs(GameConfiguration.GetMultiplayerPlayerIDs()) do
		local cfg = PlayerConfigurations[id];
		if id ~= localID and cfg ~= nil
			and ((cfg:IsHuman() and cfg:GetSlotStatus() == SlotStatus.SS_TAKEN)
				or (avecObservateurs and cfg:GetSlotStatus() == SlotStatus.SS_OBSERVER)) and Network.IsPlayerConnected(id) then
			table.insert(ids, id);
		end
	end
	return ids;
end

-- Hôte : ceux sans le proxy (ou sans le jeton de ce salon, ou dont l'annonce est restée d'un autre
-- joueur), ceux d'une autre version avec leur version, et les jetons de tous ceux dont l'annonce
-- porte le jeton de ce salon.
local function BGD_Bilan()
	local sans, autres, jetons = {}, {}, {};
	local occurrences = BGD_Occurrences();
	for _, id in ipairs(BGD_AutresHumains()) do
		local nom = Locale.Lookup(PlayerConfigurations[id]:GetPlayerName());
		local version, jeton, perso = BGD_AnnonceDe(id, occurrences);
		if version == nil or jeton ~= BGD.jeton then
			table.insert(sans, nom);
		else
			table.insert(jetons, perso);
			if version ~= BGD.version then
				table.insert(autres, nom .. " (" .. version .. ")");
			end
		end
	end
	return sans, autres, jetons;
end

-- L'hôte a-t-il reçu notre annonce de ce salon ? (son verdict porte notre jeton)
local function BGD_HoteNousVoit()
	local hote = Network.GetGameHostPlayerID();
	local _, jetonHote = BGD_LireAnnonce(BGD_Valeur(hote, BGD_CLE_VERSION));
	local _, jeton, _, jetons = BGD_LireVerdict(BGD_Valeur(hote, BGD_CLE_VERDICT));
	return jeton ~= nil and jeton == jetonHote and BGD.perso ~= nil and jetons[BGD.perso] == true;
end

-- Les correctifs POL sont-ils actifs pour cette partie, d'après le verdict de l'hôte ?
local function BGD_PolActifs()
	if not BGD_Concerne() then return false; end
	local version, jeton, actif = BGD_LireVerdict(BGD_Valeur(Network.GetGameHostPlayerID(), BGD_CLE_VERDICT));
	if not actif or version ~= BGD.version then return false; end
	if Network.IsGameHost() then
		return jeton == BGD.jeton;
	end
	return BGD_HoteNousVoit();
end

-- Host: does every other connected human announce our drop protection level, with this lobby's
-- token? Their version does not matter.
local function BGD_DepartsPourTous()
	if BGD.niveau == nil then return false; end
	local occurrences = BGD_Occurrences();
	for _, id in ipairs(BGD_AutresHumains()) do
		local niveau, jeton = BGD_NiveauDe(id, occurrences);
		if niveau ~= BGD.niveau or jeton ~= BGD.jeton then return false; end
	end
	return true;
end

-- Is the drop protection on for this game? With POL; otherwise from the host's drop verdict, if it is
-- of our level and of this lobby, and the host sees us (BGD_HoteNousVoit).
local function BGD_DepartsActifs()
	if BGD_PolActifs() then return true; end
	if not BGD_Concerne() or BGD.niveau == nil then return false; end
	local hote = Network.GetGameHostPlayerID();
	local niveau, jeton, actif = BGD_LireVerdictDeparts(BGD_Valeur(hote, BGD_CLE_VERDICT_DEPARTS));
	if not actif or niveau ~= BGD.niveau then return false; end
	if Network.IsGameHost() then
		return jeton == BGD.jeton;
	end
	local _, jetonHote = BGD_LireAnnonce(BGD_Valeur(hote, BGD_CLE_VERSION));
	return jeton == jetonHote and BGD_HoteNousVoit();
end

-- a ET b, bit à bit, pour deux entiers positifs : ce Lua n'a pas d'opérateur bit à bit.
local function BGD_EtBits(a, b)
	local r, poids = 0, 1;
	while a > 0 and b > 0 do
		if a % 2 == 1 and b % 2 == 1 then r = r + poids; end
		a, b, poids = math.floor(a / 2), math.floor(b / 2), poids * 2;
	end
	return r;
end

-- Bits annoncés par un emplacement "<bits>#<jeton personnel>" -> bits, jeton personnel ; nil si la
-- valeur manque ou n'a pas cette forme.
local function BGD_LireBits(valeur)
	if type(valeur) ~= "string" then return nil; end
	local bits, perso = string.match(valeur, "^(%d+)#([^@#:,]+)$");
	if bits == nil then return nil; end
	return tonumber(bits), perso;
end

-- Verdict des bits "<bits>@<jeton de l'hôte>" -> bits, jeton de l'hôte ; nil si la valeur manque ou
-- n'a pas cette forme.
local function BGD_LireVerdictBits(valeur)
	if type(valeur) ~= "string" then return nil; end
	local bits, jeton = string.match(valeur, "^(%d+)@([^@#:]*)$");
	if bits == nil then return nil; end
	return tonumber(bits), jeton;
end

local function BGD_FixerPolBits(bits, raison)
	if Civ6Proxy_FixerPolBits ~= nil then
		Civ6Proxy_FixerPolBits(bits, raison);
	end
end

-- Hôte : nos bits que chaque autre humain connecté annonce aussi, avec une annonce valide de ce salon
-- et le même jeton personnel. Un humain qui n'annonce pas de bits (un Mac qui n'en pose aucun) n'en a
-- aucun.
local function BGD_PolBitsPourTous()
	local bits = BGD.bits or 0;
	local occurrences = BGD_Occurrences();
	for _, id in ipairs(BGD_AutresHumains()) do
		local version, jeton, perso = BGD_AnnonceDe(id, occurrences);
		local siens, sPerso = BGD_LireBits(BGD_Valeur(id, BGD_CLE_POL_BITS));
		if version == nil or jeton ~= BGD.jeton or siens == nil or sPerso ~= perso then return 0; end
		bits = BGD_EtBits(bits, siens);
	end
	return bits;
end

-- Les bits actifs pour cette partie : avec les correctifs POL seulement, ceux du verdict de l'hôte de
-- ce salon que cette machine a aussi.
local function BGD_PolBitsActifs()
	if BGD.bits == nil or not BGD_PolActifs() then return 0; end
	local hote = Network.GetGameHostPlayerID();
	local bits, jeton = BGD_LireVerdictBits(BGD_Valeur(hote, BGD_CLE_VERDICT_POL_BITS));
	if bits == nil then return 0; end
	if Network.IsGameHost() then
		if jeton ~= BGD.jeton then return 0; end
	else
		local _, jetonHote = BGD_LireAnnonce(BGD_Valeur(hote, BGD_CLE_VERSION));
		if jeton ~= jetonHote then return 0; end
	end
	return BGD_EtBits(bits, BGD.bits);
end

-- Les contrôles suivent le verdict et le roster, sans modifier les valeurs de la partie.
local function BGD_ActualiserOptions()
	if not BGD.ouvert or ContextPtr:IsHidden() or SetupParameters == nil
		or SetupParameters.BGD_PolDisponible == nil then return; end
	local pol = SetupParameters.BGD_PolDisponible(false);
	local pings = SetupParameters.BGD_PolDisponible(true);
	if BGD.optionsPol ~= pol or BGD.optionsPings ~= pings then
		BGD.optionsPol, BGD.optionsPings = pol, pings;
		-- Rafraîchissement local seulement : aucun BroadcastGameConfig ni changement de Prêt.
		if GameSetup_RefreshParameters ~= nil then GameSetup_RefreshParameters(); end
	end
end

-- Takes a broadcast credit; false when there is none left.
function BGD.DebitPrendre()
	if Controls == nil or Controls.BGD_SalonMinuteur == nil then return true; end
	if BGD.credits <= 0 then return false; end
	BGD.credits = BGD.credits - 1;
	if BGD.credits == 0 then
		BGD.debitTics = math.min(BGD.debitTics * 2, BGD.DEBIT_TICS_MAX);
		BGD_Journal("announcement broadcasts throttled: one every " .. BGD.debitTics .. " ticks");
	end
	return true;
end

-- One timer tick of the throttle.
function BGD.DebitTic()
	if BGD.credits >= BGD.DEBIT_CAPACITE then return; end
	BGD.debitAttente = BGD.debitAttente + 1;
	if BGD.debitAttente < BGD.debitTics then return; end
	BGD.debitAttente = 0;
	BGD.credits = BGD.credits + 1;
	if BGD.credits >= BGD.DEBIT_CAPACITE then
		BGD.debitTics = BGD.DEBIT_TICS;
	end
end

-- The lobby hides (the game is launching): values held back are already applied here and must not stay
-- here alone. Sent once, as they are, without credit: the verdict is not worked out again once hidden.
-- Called when it hides, then by PlayerInfoChanged and the timer, which may not run while hidden.
function BGD.EnvoyerRetenue()
	if not BGD.aDiffuser then return; end
	BGD.aDiffuser = false;
	if BGD_Concerne() and (Network.IsInSession == nil or Network.IsInSession()) then
		Network.BroadcastPlayerInfo();
	end
end

-- Écrit notre annonce, et pour l'hôte le verdict, dans notre configuration de joueur ; ne la
-- diffuse que si elle a changé (ou si un changement attend encore de partir), sinon chaque
-- PlayerInfoChanged en relancerait un. `force` (true) : sans égard au débit, et sans y compter.
local function BGD_Publier(force)
	if not BGD_Concerne() then return; end
	local cfg = PlayerConfigurations[Network.GetLocalPlayerID()];
	if cfg == nil then return; end
	-- Jeton tiré une fois par ouverture du salon ; l'identité relue à chaque fois, au cas où le nom
	-- réseau arriverait après la première annonce.
	if BGD.persoJeton == nil then
		BGD.persoJeton = Civ6Proxy_Jeton();
	end
	BGD.perso = BGD.persoJeton .. "~" .. BGD_Identite(Network.GetLocalPlayerID());
	local jetonHote = BGD_JetonDeLHote();
	local annonce = BGD.version .. "@" .. jetonHote .. "#" .. BGD.perso;
	local change = BGD.aDiffuser;
	if cfg:GetValue(BGD_CLE_VERSION) ~= annonce then
		cfg:SetValue(BGD_CLE_VERSION, annonce);
		change = true;
	end
	-- Images et sons des signaux en place (posés par le proxy de démarrage) : notre jeton de ce
	-- salon, qu'une valeur restée d'une sauvegarde ne peut pas porter. Lu par l'hôte au lancement.
	local medias = (Civ6Proxy_MediasPings ~= nil and Civ6Proxy_MediasPings() == 1) and BGD.perso or "";
	-- Une chaîne vide relue donne nil (sans media, sur Mac par exemple) : sans le « or "" », chaque
	-- publication la réécrirait, BroadcastPlayerInfo relancerait PlayerInfoChanged, et le salon
	-- tournerait en boucle.
	if (cfg:GetValue(BGD_CLE_MEDIAS) or "") ~= medias then
		cfg:SetValue(BGD_CLE_MEDIAS, medias);
		change = true;
	end
	-- Our drop protection level with our token of this lobby, read by the host whatever our version.
	local departs = (BGD.niveau ~= nil) and (BGD.niveau .. "#" .. BGD.perso) or "";
	if cfg:GetValue(BGD_CLE_DEPARTS) ~= departs then
		cfg:SetValue(BGD_CLE_DEPARTS, departs);
		change = true;
	end
	-- Our sync level, the same way. An empty string reads back as nil: without the "or",
	-- each publication would write it again (see BGD_CLE_MEDIAS).
	local niveauSynchro = Civ6Proxy_NiveauSynchro ~= nil and Civ6Proxy_NiveauSynchro() or nil;
	local synchro = (niveauSynchro ~= nil) and (string.format("%d", niveauSynchro) .. "#" .. BGD.perso) or "";
	if (cfg:GetValue(BGD_CLE_SYNCHRO) or "") ~= synchro then
		cfg:SetValue(BGD_CLE_SYNCHRO, synchro);
		change = true;
	end
	-- Our compact sync protocol, the same way, read by partie.lua. Apart from the version: a machine
	-- without it (another exe, a build without it) keeps the POL fixes with the others.
	local protocole = Civ6Proxy_SynchroCompacteProtocole ~= nil and Civ6Proxy_SynchroCompacteProtocole() or 0;
	local compacte = (protocole ~= nil and protocole > 0) and (string.format("%d", protocole) .. "#" .. BGD.perso) or "";
	if (cfg:GetValue(BGD_CLE_COMPACTE) or "") ~= compacte then
		cfg:SetValue(BGD_CLE_COMPACTE, compacte);
		change = true;
	end
	-- Les bits des correctifs POL de notre portage avec notre jeton de ce salon ; "" sans eux
	-- (un Mac qui n'en pose aucun).
	-- Même garde que BGD_MEDIAS : une chaîne vide relue donne nil.
	local bits = (BGD.bits ~= nil) and (string.format("%d", BGD.bits) .. "#" .. BGD.perso) or "";
	if (cfg:GetValue(BGD_CLE_POL_BITS) or "") ~= bits then
		cfg:SetValue(BGD_CLE_POL_BITS, bits);
		change = true;
	end
	if Network.IsGameHost() then
		local sans, autres, jetons = BGD_Bilan();
		local verdict = BGD.version .. "@" .. jetonHote .. ":"
			.. ((#sans == 0 and #autres == 0) and "1" or "0") .. ":" .. table.concat(jetons, ",");
		if cfg:GetValue(BGD_CLE_VERDICT) ~= verdict then
			cfg:SetValue(BGD_CLE_VERDICT, verdict);
			change = true;
		end
		local verdictDeparts = (BGD.niveau or "0") .. "@" .. jetonHote .. ":" .. (BGD_DepartsPourTous() and "1" or "0");
		if cfg:GetValue(BGD_CLE_VERDICT_DEPARTS) ~= verdictDeparts then
			cfg:SetValue(BGD_CLE_VERDICT_DEPARTS, verdictDeparts);
			change = true;
		end
		local verdictBits = string.format("%d", BGD_PolBitsPourTous()) .. "@" .. jetonHote;
		if cfg:GetValue(BGD_CLE_VERDICT_POL_BITS) ~= verdictBits then
			cfg:SetValue(BGD_CLE_VERDICT_POL_BITS, verdictBits);
			change = true;
		end
	else
		-- Client : pas de verdict dans notre emplacement. Un verdict resté de l'hôte qui l'occupait
		-- avant un swap serait pris pour le nôtre si nous devenions hôte en partie (en-tête).
		for _, cle in ipairs({ BGD_CLE_VERDICT, BGD_CLE_VERDICT_DEPARTS, BGD_CLE_VERDICT_POL_BITS }) do
			if (cfg:GetValue(cle) or "") ~= "" then
				cfg:SetValue(cle, "");
				change = true;
			end
		end
	end
	if change and force ~= true and not BGD.DebitPrendre() then
		BGD.aDiffuser = true;  -- BGD_Tic sends it
	elseif change then
		BGD.aDiffuser = false;  -- before the broadcast, which can raise PlayerInfoChanged here at once
		Network.BroadcastPlayerInfo();
		BGD_Journal("annonce " .. annonce .. (Network.IsGameHost() and (", verdict " .. tostring(cfg:GetValue(BGD_CLE_VERDICT))
			.. ", drop verdict " .. tostring(cfg:GetValue(BGD_CLE_VERDICT_DEPARTS))
			.. ", POL bits verdict " .. tostring(cfg:GetValue(BGD_CLE_VERDICT_POL_BITS))) or ""));
	end
	-- L'état lu par le proxy de GameCore suit le verdict jusqu'au lancement.
	Civ6Proxy_FixerPol(BGD_PolActifs() and 1 or 0, "verdict de l'hôte");
	BGD_FixerDeparts(BGD_DepartsActifs() and 1 or 0, "host verdict");
	BGD_FixerPolBits(BGD_PolBitsActifs(), "host verdict");
	BGD_ActualiserOptions();
end

-- Un message dans le chat, pour tous, une fois par contenu.
local function BGD_Dire(texte)
	if texte ~= BGD.message then
		BGD.message = texte;
		Network.SendChat(texte, ChatTargetTypes.CHATTARGET_ALL, -1);
		BGD_Journal("message : " .. texte);
	end
end

-- Hôte : le bilan.
local function BGD_MessageDeLHote()
	local sans, autres = BGD_Bilan();
	local texte;
	if #sans == 0 and #autres == 0 then
		BGD_Dire("[COLOR_GREEN]BGE - " .. BGD_TxtAnglais("LOC_BGD_CHAT_TOUS", BGD.version) .. "[ENDCOLOR]");
		return;
	elseif #autres == 0 then
		texte = BGD_TxtAnglais("LOC_BGD_CHAT_SANS", table.concat(sans, ", "));
	elseif #sans == 0 then
		texte = BGD_TxtAnglais("LOC_BGD_CHAT_AUTRES", BGD.version, table.concat(autres, ", "));
	else
		texte = BGD_TxtAnglais("LOC_BGD_CHAT_SANS_AUTRES", table.concat(sans, ", "), BGD.version, table.concat(autres, ", "));
	end
	BGD_Dire("[COLOR_RED]BGE - " .. texte .. "[ENDCOLOR]");
end

-- Client : si l'hôte ne nous voit pas, le premier client équipé le dit. Équipé : son annonce a
-- changé depuis l'ouverture du salon (une annonce restée d'une sauvegarde ne change pas).
local function BGD_MessageDUnClient()
	if BGD_HoteNousVoit() then return; end
	local moi = Network.GetLocalPlayerID();
	local hote = Network.GetGameHostPlayerID();
	for _, id in ipairs(BGD_AutresHumains()) do
		local valeur = BGD_Valeur(id, BGD_CLE_VERSION);
		if id < moi and id ~= hote and BGD_AnnonceDe(id) ~= nil and valeur ~= BGD.instantane[id] then
			return;  -- un client équipé avant nous s'en charge
		end
	end
	BGD_Dire("[COLOR_RED]BGE - " .. BGD_TxtAnglais("LOC_BGD_CHAT_HOTE_SANS") .. "[ENDCOLOR]");
end

local function BGD_MessageDuLancement()
	BGD.avis = nil;
	if Network.IsGameHost() then
		BGD_MessageDeLHote();
	else
		BGD_MessageDUnClient();
	end
end

-- Au démarrage du compte à rebours, sur chaque machine : annonce et verdict à jour, message, et la
-- conclusion locale au journal.
local function BGD_AvantLancement()
	if not BGD_Concerne() then return; end
	BGD_Publier(true);
	local doute;
	if Network.IsGameHost() then
		local sans, autres = BGD_Bilan();
		doute = #sans > 0 or #autres > 0;
	else
		doute = not BGD_HoteNousVoit();
		if doute and Network.IsPlayerHotJoining ~= nil and Network.IsPlayerHotJoining(Network.GetLocalPlayerID()) then
			BGD_Journal("lancement : game in progress, the host's verdict does not name this machine yet");
			BGD.avis = nil;
			return;
		end
	end
	if doute and Controls ~= nil and Controls.BGD_SalonMinuteur ~= nil then
		BGD.avis = BGD_AVIS_TICS;
	else
		BGD_MessageDuLancement();
	end
	BGD_Journal("lancement : correctifs POL " .. (BGD_PolActifs() and "actifs" or "désactivés"));
	BGD_Journal("launch: drop protection " .. (BGD_DepartsActifs() and "on" or "off"));
end

local function BGD_Protege(f)
	return function(...)
		local ok, err = pcall(f, ...);
		if not ok then
			BGD_Journal("erreur : " .. tostring(err));
		end
	end
end

-- Un message, tel quel, pour tous (annonce, bilan du BGE Check : pas de déduplication).
local function BGD_Envoyer(texte)
	Network.SendChat(texte, ChatTargetTypes.CHATTARGET_ALL, -1);
	BGD_Journal("message : " .. texte);
end

local function BGD_Prive(texte, id)
	Network.SendChat(texte, ChatTargetTypes.CHATTARGET_PLAYER or ChatTargetTypes.CHATTARGET_ALL, id);
end

local function BGD_Nom(id)
	local cfg = PlayerConfigurations[id];
	return cfg and Locale.Lookup(cfg:GetPlayerName()) or ("#" .. tostring(id));
end

-- Annonce d'arrivée : cette machine a BetterGameExperience actif, à telle version.
local function BGD_Session()
	local ok, id = pcall(function() return Network.GetSessionID(); end);
	return ok and id or nil;
end

-- Version du jeu sans table d'adresses : aucun correctif ne se pose. La machine ne s'annonce pas
-- (Civ6Proxy_Version rend nil), mais le dit à tous, pour que personne ne prenne un défaut de son jeu
-- pour un défaut de BetterGameExperience.
local function BGD_VersionNonPriseEnCharge()
	return Civ6Proxy_ExeInconnu ~= nil and Civ6Proxy_ExeInconnu() == 1;
end

local function BGD_Annoncer()
	BGD.annonce = false;
	local inconnue = BGD_VersionNonPriseEnCharge();
	if not BGD_Concerne() and not (inconnue and BGD.ouvert and GameConfiguration.IsNetworkMultiplayer()
		and not GameConfiguration.IsHotseat() and not GameConfiguration.IsPlayByCloud()) then
		return;
	end
	local session = BGD_Session();
	if session ~= nil and session == BGD.session then
		BGD_Journal("annonce déjà faite dans la session " .. tostring(session));
		return;
	end
	BGD.session = session;
	if BGD.version ~= nil then
		BGD_Envoyer("[COLOR_GREEN]BGE - " .. BGD_TxtAnglais("LOC_BGD_CHAT_ANNONCE", BGD_Nom(Network.GetLocalPlayerID()), BGD.version) .. "[ENDCOLOR]");
	end
	if inconnue then
		BGD_Envoyer("[COLOR_RED]BGE - " .. BGD_TxtAnglais("LOC_BGD_CHAT_EXE", BGD_Nom(Network.GetLocalPlayerID())) .. "[ENDCOLOR]");
	end
end

-- Salon d'une partie en réseau en direct, que BetterGameExperience soit actif ou non (réponse au BGE Check).
local function BGD_SalonEnReseau()
	return BGD.ouvert and GameConfiguration.IsNetworkMultiplayer()
		and not GameConfiguration.IsHotseat() and not GameConfiguration.IsPlayByCloud();
end

local function BGD_Liste(t)
	return #t > 0 and table.concat(t, ", ") or "-";
end

-- Hôte : bilan du BGE Check, pour tous. L'hôte est compté avec sa propre version.
local function BGD_CheckBilan()
	local c = BGD.check;
	BGD.check = nil;
	if c == nil then return; end
	local memes, autres, inactifs, muets = { BGD_Nom(Network.GetLocalPlayerID()) }, {}, {}, {};
	for _, id in ipairs(c.ordre) do
		local r = c.reponses[id];
		local nom = BGD_Nom(id);
		if r == nil then
			if Network.IsPlayerConnected(id) then table.insert(muets, nom); end
		elseif not r.actif then
			table.insert(inactifs, nom .. " (" .. r.version .. ")");
		elseif r.version ~= BGD.version then
			table.insert(autres, nom .. " (" .. r.version .. ")");
		else
			table.insert(memes, nom);
		end
	end
	if #autres == 0 and #inactifs == 0 and #muets == 0 then
		BGD_Envoyer("[COLOR_GREEN]BGE - " .. BGD_TxtAnglais("LOC_BGD_CHAT_CHECK_OK", BGD.version, BGD_Liste(memes)) .. "[ENDCOLOR]");
	else
		BGD_Envoyer("[COLOR_RED]BGE - " .. BGD_TxtAnglais("LOC_BGD_CHAT_CHECK_ECARTS", BGD.version,
			BGD_Liste(memes), BGD_Liste(autres), BGD_Liste(inactifs), BGD_Liste(muets)) .. "[ENDCOLOR]");
	end
end

-- Hôte : le bouton ne sert que dans un salon où BetterGameExperience est actif chez lui, minuteur
-- présent (sans lui, pas de délai pour ceux qui ne répondent pas). Caché pendant le draft de MPH :
-- son bouton RESET prend la même place.
local function BGD_CheckBouton()
	local b = Controls ~= nil and Controls.BGD_CheckButton;
	if not b then return; end
	local montrer = BGD_Concerne() and Network.IsGameHost() and Controls.BGD_SalonMinuteur ~= nil;
	if montrer and Controls.ResetButton ~= nil and not Controls.ResetButton:IsHidden() then
		montrer = false;
	end
	b:SetHide(not montrer);
	b:SetDisabled(BGD.check ~= nil);
end

-- Hôte : clic sur le bouton BGE Check.
local function BGD_CheckLancer()
	if BGD.check ~= nil or not BGD_Concerne() or not Network.IsGameHost() then return; end
	local c = { jeton = Civ6Proxy_Jeton(), ordre = BGD_AutresHumains(), attendus = {}, reponses = {}, tics = 0 };
	BGD.check = c;
	BGD_Journal("BGE Check : demande " .. c.jeton .. " à " .. #c.ordre .. " joueur(s)");
	for _, id in ipairs(c.ordre) do
		c.attendus[id] = true;
		BGD_Prive(BGD_CHECK_DEMANDE .. c.jeton, id);
	end
	if #c.ordre == 0 then
		BGD_CheckBilan();
	end
	BGD_CheckBouton();
end

-- Hôte : tous ceux qu'on attend ont-ils répondu (ou sont-ils partis) ?
local function BGD_CheckComplet(c)
	for _, id in ipairs(c.ordre) do
		if c.reponses[id] == nil and Network.IsPlayerConnected(id) then return false; end
	end
	return true;
end

-- Messages cachés du BGE Check, sur chaque machine (Events.MultiplayerChat).
local function BGD_CheckChat(fromPlayer, toPlayer, text)
	if type(text) ~= "string" or string.sub(text, 1, 5) ~= ".bgd_" then return; end
	if fromPlayer == Network.GetLocalPlayerID() or not BGD_SalonEnReseau() then return; end
	local hote = Network.GetGameHostPlayerID();
	if BGD.ConfigChat ~= nil and BGD.ConfigChat(fromPlayer, text) then
		return;  -- the host's settings fingerprint (.bgd_cfg)
	end
	if string.sub(text, 1, #BGD_CHECK_DEMANDE) == BGD_CHECK_DEMANDE then
		local jeton = string.match(string.sub(text, #BGD_CHECK_DEMANDE + 1), "^(%w+)$");
		if jeton == nil or fromPlayer ~= hote then return; end
		local version = (Civ6Proxy_VersionInstallee ~= nil and Civ6Proxy_VersionInstallee()) or "?";
		local actif = Civ6Proxy_Version() ~= nil;
		BGD_Prive(BGD_CHECK_REPONSE .. jeton .. " " .. version .. " " .. (actif and "1" or "0"), hote);
		BGD_Journal("BGE Check : réponse " .. version .. (actif and " (actif)" or " (inactif)"));
	elseif string.sub(text, 1, #BGD_CHECK_REPONSE) == BGD_CHECK_REPONSE then
		local c = BGD.check;
		if c == nil or not Network.IsGameHost() or not c.attendus[fromPlayer] then return; end
		local jeton, version, actif = string.match(string.sub(text, #BGD_CHECK_REPONSE + 1), "^(%w+) ([%w%.%+%-_%?]+) ([01])$");
		if jeton ~= c.jeton then return; end
		c.reponses[fromPlayer] = { version = version, actif = actif == "1" };
		if BGD_CheckComplet(c) then
			BGD_CheckBilan();
			BGD_CheckBouton();
		end
	end
end

-- Salon de MPH : MPH descend le tableau des joueurs de 66 px (PrimaryPanelStack à 180 au lieu de
-- 114 dans le jeu de base) pour y loger son draft (phase, consignes, bans, votes de carte), et une
-- partie rechargée montre son libellé de phase sans texte, dont la valeur du XML est « . ». Hors
-- draft, on vide ce libellé et on remonte le tableau de BGD.ESPACE px, agrandi d'autant (son bas ne
-- bouge pas) ; le bandeau des colonnes (HeaderStack) et la version de MPH (PhaseLabel_Version)
-- remontent avec lui. Dès qu'un contrôle du draft paraît, la mise en page de MPH revient.
BGD.ESPACE = 52;
BGD.DRAFT = { "PhaseButton", "ResetButton", "PhaseLabel_hint", "BanLabel", "BanPullDown",
	"BanMadeLabel", "PickMadeLabel", "PickedMapLabel", "BanMapLabel", "BanMapPullDown", "MapPoolLabel",
	"clockLabel", "RefreshLabel", "VoteMapScriptPullDown", "VoteMapAgePullDown", "VoteMapTempPullDown",
	"VoteMapScriptLabel", "VoteMapAgeLabel", "VoteMapTempLabel" };
BGD.mise = nil;  -- { y, version, gain } : positions de MPH et place rendue

function BGD.DraftVisible()
	for _, nom in ipairs(BGD.DRAFT) do
		local c = Controls[nom];
		if c ~= nil and not c:IsHidden() then return true; end
	end
	local phase = Controls.PhaseLabel;
	if not phase:IsHidden() then
		local t = phase:GetText();
		if t ~= nil and t ~= "" and t ~= "." then return true; end
	end
	return false;
end

function BGD.MiseEnPage()
	if Controls == nil or Controls.PhaseLabel == nil or Controls.PrimaryPanelStack == nil or Controls.PrimaryStackGrid == nil then
		return;  -- pas le salon de MPH
	end
	local pile, grille = Controls.PrimaryPanelStack, Controls.PrimaryStackGrid;
	if BGD.mise == nil then
		-- Remontent ensemble : le tableau, le bandeau de ses colonnes (un contrôle à part) et la
		-- version de MPH. Positions de MPH notées une fois.
		BGD.mise = { y = pile:GetOffsetY(), gain = 0, origines = {} };
		for _, nom in ipairs({ "PrimaryPanelStack", "HeaderStack", "PhaseLabel_Version" }) do
			if Controls[nom] ~= nil then BGD.mise.origines[nom] = Controls[nom]:GetOffsetY(); end
		end
		if BGD.mise.y < 114 + BGD.ESPACE then
			BGD_Journal("mise en page de MPH inattendue (tableau à " .. tostring(BGD.mise.y) .. ") : laissée telle quelle");
		end
	end
	local m = BGD.mise;
	if m.y < 114 + BGD.ESPACE then return; end
	if not Controls.PhaseLabel:IsHidden() and Controls.PhaseLabel:GetText() == "." then
		Controls.PhaseLabel:SetText("");
	end
	local gain = BGD.DraftVisible() and 0 or BGD.ESPACE;
	if gain == m.gain then return; end
	for nom, y in pairs(m.origines) do
		Controls[nom]:SetOffsetY(y - gain);
	end
	grille:SetSizeY(grille:GetSizeY() + gain - m.gain);
	m.gain = gain;
	pile:CalculateSize();
	if RealizeGridSize ~= nil then RealizeGridSize(); end
end

-- Un tic du minuteur (environ 0,5 s), tant que le salon est ouvert : débit des diffusions, annonce
-- différée, bouton, délai du BGE Check.
local function BGD_Tic()
	BGD.DebitTic();
	if ContextPtr:IsHidden() then
		BGD.EnvoyerRetenue();
	elseif BGD.aDiffuser and BGD.credits > 0 then
		BGD_Publier();
	end
	BGD_ActualiserOptions();
	if BGD.annonce then
		BGD_Annoncer();
	end
	if BGD.avis ~= nil then
		BGD.avis = BGD.avis - 1;
		if BGD.avis <= 0 then
			BGD_Publier(true);
			BGD_MessageDuLancement();
		end
	end
	local c = BGD.check;
	if c ~= nil then
		c.tics = c.tics + 1;
		if c.tics >= BGD_CHECK_DELAI or BGD_CheckComplet(c) then
			BGD_CheckBilan();
		end
	end
	if BGD.ConfigTic ~= nil then
		BGD.ConfigTic();
	end
	if BGD.ReconstruireTic ~= nil then
		BGD.ReconstruireTic();
	end
	BGD_CheckBouton();
	BGD.MiseEnPage();
end

-- (Re)lance le minuteur ; sans lui, l'annonce part tout de suite.
local function BGD_Armer()
	local m = Controls ~= nil and Controls.BGD_SalonMinuteur;
	if not m then
		if BGD.annonce then BGD_Annoncer(); end
		return;
	end
	m:SetToBeginning();
	m:Play();
	BGD_CheckBouton();
	BGD.MiseEnPage();
end

-- Nouvelle ouverture du salon (partie créée, rejointe ou rechargée), ou nouvel hôte : nouveaux
-- jetons, instantané des annonces présentes, puis la nôtre. Les autres se réannoncent en voyant le
-- nouveau jeton de l'hôte.
local function BGD_Ouverture(migration)
	BGD.ouvert = true;
	BGD.openedSession = BGD_Session();
	-- A remap request left by a game that is gone (startup_proxy/src/remap.rs) must not reach the
	-- next game created or loaded from this lobby.
	if Civ6Proxy_RemapOublier ~= nil then
		Civ6Proxy_RemapOublier();
	end
	-- Game settings as this machine has them now: the next GameConfigChanged that brings the same
	-- settings keeps the "Ready" (see BGD.Empreinte, below).
	if BGD.ConfigOuverture ~= nil then
		BGD.ConfigOuverture();
	end
	-- Correctifs POL coupés jusqu'au verdict ; disponibilité relue, elle change quand le proxy de
	-- GameCore se charge (première partie) ou que ses réglages changent.
	Civ6Proxy_FixerPol(0, "ouverture du salon");
	if Civ6Proxy_FixerSynchro ~= nil then
		Civ6Proxy_FixerSynchro(-1);
	end
	BGD_FixerDeparts(0, "lobby opened");
	if Civ6Proxy_PrioritesTour ~= nil then
		Civ6Proxy_PrioritesTour(0);
	end
	if Civ6Proxy_DureeGuerre ~= nil then
		Civ6Proxy_DureeGuerre("0");
	end
	BGD_FixerPolBits(0, "lobby opened");
	BGD.version, BGD.raison = Civ6Proxy_Version();
	if BGD.version == nil then
		BGD_Journal("pas d'annonce : " .. tostring(BGD.raison));
	end
	BGD.niveau = (BGD.version ~= nil and Civ6Proxy_NiveauDeparts ~= nil) and string.format("%d", Civ6Proxy_NiveauDeparts()) or nil;
	BGD.bits = (BGD.version ~= nil and Civ6Proxy_PolBits ~= nil) and Civ6Proxy_PolBits() or nil;
	BGD.jeton = nil;
	BGD.perso = nil;
	BGD.persoJeton = nil;
	BGD.message = nil;
	BGD.instantane = {};
	BGD.check = nil;
	BGD.avis = nil;
	BGD.optionsPol, BGD.optionsPings = nil, nil;
	BGD.annonce = (migration ~= true);
	BGD.DebitOuverture();
	if BGD_Concerne() then
		for _, id in ipairs(GameConfiguration.GetMultiplayerPlayerIDs()) do
			BGD.instantane[id] = BGD_Valeur(id, BGD_CLE_VERSION);
		end
	end
	BGD_Publier();
	BGD_Armer();
end

-- Back from the lobby's Game Setup tab (HostGame_ShowStagingRoom, offered only inside a session):
-- same lobby, so tokens and POL are kept, and the announcement and verdict catch up on what changed
-- while the lobby was hidden. Anything else opens the lobby as new.
local function BGD_BackToStagingRoom()
	if not BGD.ouvert or BGD_Session() ~= BGD.openedSession then
		BGD_Ouverture();
		return;
	end
	BGD_Journal("back from Game Setup, tokens kept");
	BGD_Publier();
	BGD_Armer();
end

-- Correctif : au chargement d'une partie, le salon de MPH affiche tout emplacement sous le maximum
-- de joueurs de la carte (plafonné à 50, contre 12 dans le jeu de base). Ce maximum n'est pas
-- recalculé pour une partie chargée : les cités-États reçoivent alors un menu de dirigeant, leur
-- dirigeant (LEADER_MINOR_CIV_*) n'est pas dans la liste des dirigeants et ne peut plus être
-- changé : MissingDomainValue, « Opt. joueur invalides. », Prêt grisé pour tous jusqu'à la
-- prochaine reconstruction de la liste. Seuls les civilisations majeures ont un dirigeant à choisir :
-- cette erreur-là est ignorée pour les autres.
local BGD_ErreurIgnoree = {};
local function BGD_PasMajeur(id)
	local pc = PlayerConfigurations[id];
	if pc == nil or pc.GetCivilizationLevelTypeID == nil or CivilizationLevelTypes == nil then
		return false;
	end
	local niveau = pc:GetCivilizationLevelTypeID();
	return niveau ~= nil and niveau ~= 0 and niveau ~= CivilizationLevelTypes.CIVILIZATION_LEVEL_FULL_CIV;
end
if type(GetPlayerParameterError) == "function" then
	local BGD_GetPlayerParameterError = GetPlayerParameterError;
	GetPlayerParameterError = function(id, ...)
		local err = BGD_GetPlayerParameterError(id, ...);
		local ok, ignorer = pcall(function()
			return type(err) == "table" and err.Id == "MissingDomainValue" and BGD_PasMajeur(id);
		end);
		if ok and ignorer then
			if not BGD_ErreurIgnoree[id] then
				BGD_ErreurIgnoree[id] = true;
				BGD_Journal("joueur " .. tostring(id) .. " (pas une civilisation majeure) : dirigeant hors liste ignoré");
			end
			return nil;
		end
		return err;
	end
end

-- Diagnostic : erreur d'un paramètre de joueur qui grise le bouton Prêt (« Opt. joueur
-- invalides. », vu au chargement d'une partie, levé en changeant une option de partie). Journalisé
-- à chaque changement d'état, par joueur, avec ce qu'il faut pour en trouver la cause.
local BGD_ErreurVue = {};
local function BGD_DecrireErreur(id, err)
	local t = { "joueur " .. tostring(id) .. " : erreur " .. tostring(err.Id) .. "/" .. tostring(err.Reason) };
	local pc = PlayerConfigurations[id];
	local dirigeant;
	if pc ~= nil then
		dirigeant = pc:GetLeaderTypeName();
		table.insert(t, "statut " .. tostring(pc:GetSlotStatus()) .. ", humain " .. tostring(pc:IsHuman())
			.. ", participant " .. tostring(pc:IsParticipant()) .. ", dirigeant " .. tostring(dirigeant));
	end
	table.insert(t, "état " .. tostring(GameConfiguration.GetGameState())
		.. ", base " .. tostring(DB.ConfigurationChanges and DB.ConfigurationChanges()));
	local pp = GetPlayerParameters and GetPlayerParameters(id);
	local p = pp and pp.Parameters and pp.Parameters["PlayerLeader"];
	if p == nil then
		table.insert(t, "PlayerLeader absent");
	else
		local n, trouve = 0, false;
		for _, v in ipairs(p.Values or {}) do
			n = n + 1;
			if v.Value == dirigeant then
				trouve = true;
			end
		end
		table.insert(t, "domaine " .. tostring(p.Domain) .. ", " .. n .. " valeurs, dirigeant "
			.. (trouve and "présent" or "absent") .. ", valeur " .. tostring(p.Value and p.Value.Value));
	end
	return table.concat(t, " ; ");
end
-- Correctif : en rejoignant le salon d'une partie chargée, les paramètres des joueurs sont créés
-- avant que la base de configuration n'ait les dirigeants des DLC et des mods (22 dirigeants
-- seulement). Le salon ne les recrée qu'en reconstruisant sa liste de joueurs, et un joueur n'est
-- rafraîchi qu'à un changement de ses propres infos : les IA gardaient « Opt. joueur invalides. »,
-- Prêt grisé, jusqu'à un aller-retour par l'écran de configuration (parties du 2026-11-23, chez le
-- client seulement). Une civilisation majeure dont le dirigeant est hors de la liste : la liste des
-- joueurs est reconstruite au tic suivant, comme au retour de cet écran (BuildPlayerList), une fois
-- par état de la base de configuration, pour ne jamais boucler.
function BGD.ReconstruireSiDirigeantHorsListe(id, err)
	if type(err) ~= "table" or err.Id ~= "MissingDomainValue" or BGD_PasMajeur(id) then
		return;
	end
	local pp = GetPlayerParameters and GetPlayerParameters(id);
	if pp == nil or pp.Parameters == nil or pp.Parameters["PlayerLeader"] == nil then
		return;
	end
	local base = DB.ConfigurationChanges ~= nil and DB.ConfigurationChanges() or 0;
	if BGD.reconstruitBase ~= base then
		BGD.reconstruire = { base = base, joueur = id };
	end
end

function BGD.ReconstruireTic()
	local r = BGD.reconstruire;
	if r == nil then return; end
	BGD.reconstruire = nil;
	if type(BuildPlayerList) ~= "function" or BGD.reconstruitBase == r.base
		or (ContextPtr ~= nil and ContextPtr.IsHidden ~= nil and ContextPtr:IsHidden()) then
		return;
	end
	BGD.reconstruitBase = r.base;
	BGD_Journal("joueur " .. tostring(r.joueur) .. " : dirigeant hors de la liste, liste des joueurs reconstruite (base " .. tostring(r.base) .. ")");
	BuildPlayerList();
end

local function BGD_DiagErreurs()
	if GetPlayerParameterError == nil then
		return;
	end
	local jeu = GetGameParametersError and GetGameParametersError();
	local cle = jeu and tostring(type(jeu) == "table" and (tostring(jeu.Id) .. "/" .. tostring(jeu.Reason)) or jeu);
	if cle ~= BGD_ErreurVue.jeu then
		BGD_ErreurVue.jeu = cle;
		BGD_Journal("diag : options de partie : " .. (cle and ("erreur " .. cle) or "erreur levée"));
	end
	for _, id in ipairs(GameConfiguration.GetMultiplayerPlayerIDs()) do
		local err = GetPlayerParameterError(id);
		BGD.ReconstruireSiDirigeantHorsListe(id, err);
		cle = err and (tostring(err.Id) .. "/" .. tostring(err.Reason));
		if cle ~= BGD_ErreurVue[id] then
			BGD_ErreurVue[id] = cle;
			BGD_Journal("diag : " .. (err and BGD_DecrireErreur(id, err) or ("joueur " .. tostring(id) .. " : erreur levée")));
		end
	end
end
if type(UpdateReadyButton) == "function" then
	local BGD_UpdateReadyButton = UpdateReadyButton;
	local diag = BGD_Protege(BGD_DiagErreurs);
	UpdateReadyButton = function(...)
		local r = BGD_UpdateReadyButton(...);
		diag();
		return r;
	end
end

-- ===========================================================================
-- Game settings: "Ready" kept when nothing changed, and the host's fingerprint check.
-- StagingRoom.lua (and MPH's) unreadies the local player at every GameConfigChanged, even when the
-- configuration received is the one this machine already had. Here the handler of StagingRoom.lua
-- runs inside an envelope that compares the game settings with those of the last GameConfigChanged:
-- SetLocalReady(false) called by it is ignored when they are the same.
-- When the host turns Ready, it sends the configuration to everyone again (BroadcastGameConfig:
-- nobody loses their "Ready", the settings did not change), then the fingerprint of its settings in
-- a hidden private message ".bgd_cfg <fingerprint>". A player who joins while the host is Ready gets
-- the same, BGD_CFG_TICS timer ticks after their arrival (after the configuration the game sends at
-- the arrival). Each client compares with its own settings, again at each GameConfigChanged and
-- for BGD_CFG_TICS timer ticks (the configuration may still be on its way); still different after
-- that, it says so to everyone and asks to leave the lobby and join again. Game of 2026-11-21:
-- two clients kept the city-state count (12) of the previous game while the host had 9; the map
-- generated differently on their machines and their first turn never came.
-- Settings: every Game and Map value named by the Parameters table of the configuration database,
-- the ruleset, the map script and the enabled mods (but the team pings' media mod, added by the
-- host just before the launch).
-- ===========================================================================
BGD.CFG_TICS = 4;
BGD.CFG_CHAT = ".bgd_cfg ";
BGD.CFG_MODS_EXCLUS = { ["863cf39b-8e3e-4dd9-aab1-1b4d4a66dabd"] = true };

-- BGE's own game options (option_partie.lua), counted even where Parameters lacks them.
BGD.CFG_CLES_BGE = { "BGD_DEPART_SIMULTANE", "BGD_INDICATEURS_OFF", "BGD_TEAM_PINGS", "BGD_PRIORITES_TOUR",
	"BGD_DUREE_GUERRE" };
-- Counted only when ticked: the host sends its fingerprint to every player, whatever their version,
-- and a version without this option (0.17.0 and before) does not have the key. Unticked, the
-- fingerprints stay the same; a new option goes here too.
BGD.CFG_CLES_SI_COCHEE = { BGD_PRIORITES_TOUR = true };
-- The same for an option holding a whole number: counted when it is not 0, its default. Written as a
-- whole number, so that 10, 10.0 and "10" give one fingerprint.
BGD.CFG_CLES_ENTIERES = { BGD_DUREE_GUERRE = true };
-- The number as text; nil when the option is not counted (missing, false or 0).
function BGD.ConfigEntier(v)
	if v == nil or v == false then return nil; end
	local n = tonumber(v);
	if n == 0 then return nil; end
	if n == nil or n % 1 ~= 0 then return "?" .. (type(v) == "table" and "table" or tostring(v)); end
	return "n" .. string.format("%d", n);
end
-- Newer game options that only act on each machine's own interface: no difference can desync the game.
-- Left out of the fingerprint: versions without them (0.15.0, 0.16.0) don't count them, and would be
-- told to join again. A change still takes this machine's "Ready" back.
BGD.CFG_CLES_INTERFACE = { BGD_DELEGATIONS_EQUIPE = true };

-- Byte order of SQLite's ORDER BY (BINARY), whatever the locale of the script engine.
local function BGD_OctetsAvant(x, y)
	local n = math.min(#x, #y);
	for i = 1, n do
		local a, b = string.byte(x, i), string.byte(y, i);
		if a ~= b then return a < b; end
	end
	return #x < #y;
end

function BGD.ConfigAvant(x, y)
	if x[1] ~= y[1] then return BGD_OctetsAvant(x[1], y[1]); end
	return BGD_OctetsAvant(x[2], y[2]);
end

-- Keys of the settings, read once per state of the configuration database.
function BGD.ConfigCles()
	local base = DB.ConfigurationChanges ~= nil and DB.ConfigurationChanges() or 0;
	if BGD.cfgCles ~= nil and BGD.cfgClesBase == base then
		return BGD.cfgCles;
	end
	local cles = {};
	local lignes = DB.ConfigurationQuery("SELECT DISTINCT ConfigurationGroup, ConfigurationId FROM Parameters"
		.. " WHERE ConfigurationGroup IN ('Game', 'Map') AND ConfigurationId IS NOT NULL"
		.. " ORDER BY ConfigurationGroup, ConfigurationId");
	local vues = {};
	for _, r in ipairs(lignes or {}) do
		table.insert(cles, { r.ConfigurationGroup, r.ConfigurationId });
		vues[r.ConfigurationGroup .. "." .. r.ConfigurationId] = true;
	end
	-- Les options de partie de BGE (option_partie.lua) ne sont dans Parameters que là où BGE les y a
	-- insérées : sous Windows, pas sous macOS, ni avant la première lecture des options. Toujours
	-- comptées, à leur place dans l'ordre de la requête : sans elles, un Mac et un PC n'avaient jamais
	-- la même empreinte.
	local manque = false;
	for _, id in ipairs(BGD.CFG_CLES_BGE) do
		if not vues["Game." .. id] then
			table.insert(cles, { "Game", id });
			manque = true;
		end
	end
	if manque then table.sort(cles, BGD.ConfigAvant); end
	BGD.cfgCles, BGD.cfgClesBase = cles, base;
	return cles;
end

-- A value as text, tables with sorted keys (a few levels at most).
function BGD.ConfigTexte(v, out, profondeur)
	local t = type(v);
	if t == "table" then
		if profondeur > 4 then table.insert(out, "{...}"); return; end
		local cles = {};
		for k in pairs(v) do table.insert(cles, k); end
		table.sort(cles, function(a, b) return tostring(a) < tostring(b); end);
		table.insert(out, "{");
		for _, k in ipairs(cles) do
			table.insert(out, tostring(k) .. "=");
			BGD.ConfigTexte(v[k], out, profondeur + 1);
			table.insert(out, ",");
		end
		table.insert(out, "}");
	else
		table.insert(out, string.sub(t, 1, 1) .. tostring(v));
	end
end

-- The settings of this machine, as one text; nil if they cannot be read. `comparee`: those compared
-- between machines (without BGD.CFG_CLES_INTERFACE).
function BGD.Empreinte(comparee)
	local ok, texte = pcall(function()
		local out = {};
		for _, c in ipairs(BGD.ConfigCles()) do
			local v;
			if c[1] == "Game" then v = GameConfiguration.GetValue(c[2]); else v = MapConfiguration.GetValue(c[2]); end
			if c[1] == "Game" and BGD.CFG_CLES_ENTIERES[c[2]] then
				local texte = BGD.ConfigEntier(v);
				if texte ~= nil then
					table.insert(out, c[1] .. "." .. c[2] .. "=" .. texte .. ";");
				end
			elseif not (comparee and BGD.CFG_CLES_INTERFACE[c[2]])
				and (v == true or v == 1 or c[1] ~= "Game" or not BGD.CFG_CLES_SI_COCHEE[c[2]]) then
				table.insert(out, c[1] .. "." .. c[2] .. "=");
				BGD.ConfigTexte(v, out, 0);
				table.insert(out, ";");
			end
		end
		table.insert(out, "ruleset=" .. tostring(GameConfiguration.GetRuleSet ~= nil and GameConfiguration.GetRuleSet()) .. ";");
		table.insert(out, "script=" .. tostring(MapConfiguration.GetScript ~= nil and MapConfiguration.GetScript()) .. ";");
		local mods = {};
		if GameConfiguration.GetEnabledMods ~= nil then
			for _, mod in ipairs(GameConfiguration.GetEnabledMods() or {}) do
				if not BGD.CFG_MODS_EXCLUS[mod.Id] then table.insert(mods, tostring(mod.Id)); end
			end
		end
		table.sort(mods);
		table.insert(out, "mods=" .. table.concat(mods, ","));
		return table.concat(out);
	end);
	if not ok then
		if not BGD.cfgErreurDite then
			BGD.cfgErreurDite = true;
			BGD_Journal("config: settings not readable: " .. tostring(texte));
		end
		return nil;
	end
	return texte;
end

-- Fingerprint sent in the chat: two Adler-like sums and a third one, and the length; small integers,
-- the same on every machine.
function BGD.Hacher(texte)
	local a, b, c = 1, 0, 0;
	for i = 1, #texte do
		local o = string.byte(texte, i);
		a = (a + o) % 65521;
		b = (b + a) % 65521;
		c = (c * 7 + o) % 65519;
	end
	return tostring(a) .. "-" .. tostring(b) .. "-" .. tostring(c) .. "-" .. tostring(#texte);
end

function BGD.ConfigOuverture()
	BGD.cfgVue = BGD.Empreinte();
	BGD.cfgAttente = nil;
	BGD.cfgDit = nil;
	BGD.cfgRenvoi = nil;
end

-- Host: the configuration to everyone again, then its fingerprint, privately to each player.
function BGD.HoteEnvoieConfig(raison)
	if not BGD_Concerne() or not Network.IsGameHost() then return; end
	local texte = BGD.Empreinte(true);
	if texte == nil then return; end
	BGD.cfgRenvoi = nil;
	Network.BroadcastGameConfig();
	local empreinte = BGD.Hacher(texte);
	local ids = BGD_AutresHumains();
	for _, id in ipairs(ids) do
		BGD_Prive(BGD.CFG_CHAT .. empreinte, id);
	end
	BGD_Journal("config: sent again with fingerprint " .. empreinte .. " to " .. #ids .. " player(s) (" .. raison .. ")");
end

local function BGD_HotePret()
	local cfg = PlayerConfigurations[Network.GetLocalPlayerID()];
	return cfg ~= nil and cfg:GetReady() == true;
end

-- Client: still different from the host's fingerprint?
function BGD.ConfigComparer(final)
	local attente = BGD.cfgAttente;
	if attente == nil then return; end
	local texte = BGD.Empreinte(true);
	if texte == nil then
		BGD.cfgAttente = nil;
		return;
	end
	local locale = BGD.Hacher(texte);
	if locale == attente.empreinte then
		BGD.cfgAttente = nil;
		BGD_Journal("config: same settings as the host (" .. locale .. ")" .. (attente.ecart and ", after a wait" or ""));
		return;
	end
	if not attente.ecart then
		attente.ecart = true;
		BGD_Journal("config: settings differ from the host's (" .. locale .. " here, " .. attente.empreinte .. " at the host), waiting for its configuration");
	end
	if not final then return; end
	BGD.cfgAttente = nil;
	if BGD.cfgDit == attente.empreinte then return; end
	BGD.cfgDit = attente.empreinte;
	BGD_Journal("config: still different from the host's; settings here: " .. texte);
	local nom = BGD_Nom(Network.GetLocalPlayerID());
	BGD_Envoyer("[COLOR_RED]BGE - " .. BGD_TxtAnglais("LOC_BGD_CHAT_CONFIG_DIFFERENTE", nom) .. "[ENDCOLOR]");
end

-- ".bgd_cfg <fingerprint>" from the host (BGD_CheckChat). True if the message was this one.
function BGD.ConfigChat(fromPlayer, text)
	if string.sub(text, 1, #BGD.CFG_CHAT) ~= BGD.CFG_CHAT then return false; end
	local empreinte = string.match(string.sub(text, #BGD.CFG_CHAT + 1), "^([%d%.%-]+)$");
	if empreinte == nil or fromPlayer ~= Network.GetGameHostPlayerID() or Network.IsGameHost()
		or not BGD_Concerne() then return true; end
	local minuteur = Controls ~= nil and Controls.BGD_SalonMinuteur ~= nil;
	BGD.cfgAttente = { empreinte = empreinte, tics = BGD.CFG_TICS };
	BGD.ConfigComparer(not minuteur);
	return true;
end

function BGD.ConfigTic()
	if BGD.cfgRenvoi ~= nil then
		BGD.cfgRenvoi = BGD.cfgRenvoi - 1;
		if BGD.cfgRenvoi <= 0 then
			BGD.cfgRenvoi = nil;
			if BGD_HotePret() then
				BGD.HoteEnvoieConfig("a player joined while the host is ready");
			end
		end
	end
	local attente = BGD.cfgAttente;
	if attente ~= nil then
		attente.tics = attente.tics - 1;
		BGD.ConfigComparer(attente.tics <= 0);
	end
end

do
	local dansConfig = false;  -- inside StagingRoom.lua's GameConfigChanged handler
	local change = true;       -- the settings of that GameConfigChanged differ from the last ones

	-- The handler of StagingRoom.lua, registered before this block, runs again inside an envelope.
	local evenement = Events ~= nil and Events.GameConfigChanged;
	if type(OnGameConfigChanged) == "function" and evenement ~= nil and type(evenement.Remove) == "function" then
		local base = OnGameConfigChanged;
		local ok, err = pcall(function()
			evenement.Remove(base);
			evenement.Add(function(...)
				local texte = BGD.Empreinte();
				change = texte == nil or BGD.cfgVue == nil or texte ~= BGD.cfgVue;
				if texte ~= nil then BGD.cfgVue = texte; end
				dansConfig = true;
				local ok2, err2 = pcall(base, ...);
				dansConfig = false;
				if BGD.cfgAttente ~= nil then
					BGD_Protege(BGD.ConfigComparer)(false);
				end
				if not ok2 then error(err2, 0); end
			end);
		end);
		if not ok then BGD_Journal("config: GameConfigChanged handler not wrapped: " .. tostring(err)); end
	else
		BGD_Journal("config: GameConfigChanged handler not found, Ready lost at every configuration received");
	end

	if type(SetLocalReady) == "function" then
		local base = SetLocalReady;
		SetLocalReady = function(pret, ...)
			if pret == false and dansConfig and not change then
				BGD_Journal("config: « Prêt » gardé (configuration identique)");
				return;
			end
			if pret == true then
				-- Ready is for the settings of now. Those seen when the lobby opened can have options that
				-- the game dropped since, without GameConfigChanged: the first Ready was lost.
				BGD.cfgVue = BGD.Empreinte() or BGD.cfgVue;
			end
			local avant = Network.IsGameHost() and pret == true and not BGD_HotePret();
			local r = base(pret, ...);
			if avant and BGD_HotePret() then
				BGD_Protege(BGD.HoteEnvoieConfig)("host ready");
			end
			return r;
		end
	end

	if Events ~= nil and Events.MultiplayerPlayerConnected ~= nil then
		Events.MultiplayerPlayerConnected.Add(BGD_Protege(function()
			if Network.IsGameHost() and BGD_Concerne() and BGD_HotePret() then
				BGD.cfgRenvoi = BGD.CFG_TICS;
			end
		end));
	end
end

if Civ6Proxy_FixerPol == nil or Civ6Proxy_Version == nil then
	BGD_Journal("fonctions natives absentes : pas d'annonce");
else
	local BGD_StartLaunchCountdown = StartLaunchCountdown;
	if type(BGD_StartLaunchCountdown) == "function" then
		local avant = BGD_Protege(BGD_AvantLancement);
		StartLaunchCountdown = function(...)
			avant();
			return BGD_StartLaunchCountdown(...);
		end
	else
		BGD_Journal("StartLaunchCountdown introuvable : pas de message avant le lancement");
	end
	LuaEvents.HostGame_ShowStagingRoom.Add(BGD_Protege(BGD_BackToStagingRoom));
	LuaEvents.JoiningRoom_ShowStagingRoom.Add(BGD_Protege(BGD_Ouverture));
	Events.MultiplayerHostMigrated.Add(BGD_Protege(function()
		if BGD.ouvert then
			BGD_Ouverture(true);
		end
	end));
	Events.MultiplayerChat.Add(BGD_Protege(BGD_CheckChat));
	if Controls ~= nil and Controls.BGD_SalonMinuteur ~= nil then
		local tic = BGD_Protege(BGD_Tic);
		Controls.BGD_SalonMinuteur:RegisterEndCallback(function()
			if BGD.ouvert then
				tic();
				Controls.BGD_SalonMinuteur:SetToBeginning();
				Controls.BGD_SalonMinuteur:Play();
			end
		end);
	else
		BGD_Journal("minuteur absent du XML du salon : annonce immédiate, pas de bouton BGE Check");
	end
	if Controls ~= nil and Controls.BGD_CheckButton ~= nil then
		local b = Controls.BGD_CheckButton;
		b:SetText("BGE CHECK");
		b:SetToolTipString(BGD_Txt("LOC_BGD_SALON_CHECK_AIDE"));
		b:RegisterCallback(Mouse.eLClick, BGD_Protege(BGD_CheckLancer));
		b:RegisterCallback(Mouse.eMouseEnter, function() UI.PlaySound("Main_Menu_Mouse_Over"); end);
		b:SetHide(true);
	end
	-- Partie chargée, ou salon quitté : le salon se tait (voir BGD_Concerne).
	local function fermeture()
		BGD.ouvert = false;
	end
	-- A verdict that arrives after this lobby is hidden is handled at load (chargement.lua).
	Events.LoadScreenContentReady.Add(fermeture);
	Events.LeaveGameComplete.Add(fermeture);
	-- Without the event's arguments: BGD_Publier's is `force`. No throttle once the lobby is hidden.
	Events.MultiplayerPlayerConnected.Add(BGD_Protege(function() BGD_Publier(ContextPtr:IsHidden()); end));
	-- Neither the game's StagingRoom.lua nor MPH's sets a hide handler.
	if ContextPtr.SetHideHandler ~= nil then
		ContextPtr:SetHideHandler(BGD_Protege(BGD.EnvoyerRetenue));
	end
	-- Salon visible seulement, comme PlayerInfoChanged : après le compte à rebours, le salon est
	-- caché mais encore ouvert jusqu'à l'écran de chargement, et les données de lancement sont
	-- parties avec le verdict d'alors. Un bilan refait ici (déconnexion pendant le lancement)
	-- changerait POL chez l'hôte seul. Au retour de l'onglet Game Setup, BGD_BackToStagingRoom
	-- republie.
	local function publierSiVisible()
		if not ContextPtr:IsHidden() then
			BGD_Publier();
		end
	end
	Events.MultiplayerPostPlayerDisconnected.Add(BGD_Protege(publierSiVisible));
	Events.GameConfigChanged.Add(BGD_Protege(publierSiVisible));
	Events.PlayerInfoChanged.Add(BGD_Protege(function()
		if not ContextPtr:IsHidden() then
			BGD_Publier();
		else
			BGD.EnvoyerRetenue();
			if BGD_PolActifs() then
				Civ6Proxy_FixerPol(1, "host verdict after the countdown");
			end
			if BGD_DepartsActifs() then
				BGD_FixerDeparts(1, "host verdict after the countdown");
			end
			if BGD_PolBitsActifs() ~= 0 then
				BGD_FixerPolBits(BGD_PolBitsActifs(), "host verdict after the countdown");
			end
		end
	end));
	-- Redimensionnement de MPH (changement de résolution) : il recalcule la hauteur du tableau
	-- sans la place rendue, on la rajoute.
	if type(Resize) == "function" then
		BGD.ResizeBase = Resize;
		Resize = function(...)
			BGD.ResizeBase(...);
			if BGD.mise ~= nil and BGD.mise.gain > 0 then
				BGD_Protege(function()
					Controls.PrimaryStackGrid:SetSizeY(Controls.PrimaryStackGrid:GetSizeY() + BGD.mise.gain);
					Controls.PrimaryPanelStack:CalculateSize();
					if RealizeGridSize ~= nil then RealizeGridSize(); end
				end)();
			end
		end
	end
	BGD_Journal("bloc chargé");
end

-- Messages de BetterGameDLLs reçus en anglais, affichés dans la langue du jeu ; messages « .bgd_ »
-- cachés. OnChat est la globale
-- de StagingRoom.lua (et de ses remplaçants), qu'OnMultiplayerChat appelle par son nom.
if OnChat ~= nil and BGD_TxtChat ~= nil and BGD_SalonChat == nil then
	BGD_SalonChat = true;
	local BGD_OnChatBase = OnChat;
	OnChat = function(fromPlayer, toPlayer, text, ...)
		-- Messages cachés du BGE Check (.bgd_check, .bgd_version).
		if type(text) == "string" and string.sub(text, 1, 5) == ".bgd_" then
			return;
		end
		local ok, traduit = pcall(BGD_TxtChat, text);
		if ok and traduit ~= nil then
			text = traduit;
		end
		return BGD_OnChatBase(fromPlayer, toPlayer, text, ...);
	end
end

-- ===========================================================================
-- Images et sons des signaux d'équipe : mod local « BGE - Ping assets » (DLC\BGEPings, installé
-- avec BGE, sans identifiant Workshop). Présent dans la configuration de la partie, il ferait
-- expulser tout joueur qui ne l'a pas dès son arrivée dans le salon (KICK_MOD_MISSING) : il n'y est
-- donc jamais pendant le salon. Le menu principal le laisse décoché (src/ping_assets.lua) et
-- l'hôte le retire d'une configuration qui l'a déjà (sauvegarde d'une partie jouée avec les
-- signaux) à l'ouverture du salon.
-- L'hôte ne l'ajoute qu'au lancement, juste avant Network.LaunchGame (par où passent tous les
-- lancements de StagingRoom.lua et de MPH : fin du compte à rebours, départ forcé, phases de
-- MPH), et seulement si les signaux d'équipe sont cochés et que les correctifs POL sont actifs :
-- tous les humains ont alors cette version de BGE. Chacun dit en plus dans sa configuration de
-- joueur s'il a le mod (BGD_MEDIAS, posé par le proxy de démarrage, src/medias.rs) : s'il manque
-- chez l'un d'eux, il n'est pas ajouté. La configuration part avant l'ordre de lancement.
-- StagingRoom.lua (et celui de MPH) retire le « Prêt » du joueur local à chaque GameConfigChanged :
-- quand le seul changement est l'arrivée ou le départ de ce mod, SetLocalReady(false) est ignoré.
-- ===========================================================================
do
	local BGD_MEDIA_PINGS = "863cf39b-8e3e-4dd9-aab1-1b4d4a66dabd";

	local function DansConfig()
		if type(GameConfiguration.GetEnabledMods) ~= "function" then return false; end
		for _, mod in ipairs(GameConfiguration.GetEnabledMods() or {}) do
			if mod.Id == BGD_MEDIA_PINGS then return true; end
		end
		return false;
	end

	local vu = nil;  -- présence du mod dans la configuration au dernier GameConfigChanged

	-- Hôte, à l'ouverture du salon : retire le mod (il n'y a pas de RemoveEnabledMods : la liste est
	-- refaite sans lui).
	local function Retirer()
		vu = DansConfig();
		if not Network.IsGameHost() or not vu or type(GameConfiguration.ClearEnabledMods) ~= "function" then
			return;
		end
		local autres = {};
		for _, mod in ipairs(GameConfiguration.GetEnabledMods()) do
			if mod.Id ~= BGD_MEDIA_PINGS then table.insert(autres, mod.Id); end
		end
		GameConfiguration.ClearEnabledMods();
		for _, id in ipairs(autres) do
			GameConfiguration.AddEnabledMods(id);
		end
		local reste = #(GameConfiguration.GetEnabledMods() or {});
		Network.BroadcastGameConfig();
		BGD_Journal("signaux : images et sons retirés de la configuration du salon ("
			.. reste .. " mods sur " .. #autres .. " attendus)");
	end

	-- Hôte, juste avant le lancement.
	local function Ajouter()
		if BGD.avis ~= nil and Network.IsGameHost() and BGD_Concerne() then
			BGD_MessageDuLancement();
		end
		if not Network.IsGameHost() or DansConfig() then return; end
		local pings = GameConfiguration.GetValue("BGD_TEAM_PINGS");
		if not (pings == true or pings == 1) then return; end
		if not BGD_PolActifs() then
			BGD_Journal("signaux : images et sons non ajoutés, correctifs POL inactifs");
			return;
		end
		-- Chacun doit avoir le mod sur sa machine (BGD_MEDIAS, écrit par BGD_Publier), sinon il
		-- serait expulsé au lancement : sans lui, les signaux restent sans images ni sons.
		local manquants = {};
		if Civ6Proxy_MediasPings == nil or Civ6Proxy_MediasPings() ~= 1 then
			table.insert(manquants, "hôte");
		end
		local occurrences = BGD_Occurrences();
		for _, id in ipairs(BGD_AutresHumains()) do
			local _, _, perso = BGD_AnnonceDe(id, occurrences);
			if perso == nil or BGD_Valeur(id, BGD_CLE_MEDIAS) ~= perso then
				table.insert(manquants, Locale.Lookup(PlayerConfigurations[id]:GetPlayerName()));
			end
		end
		if #manquants > 0 then
			BGD_Journal("signaux : images et sons non ajoutés, absents chez " .. table.concat(manquants, ", "));
			return;
		end
		if Modding == nil or Modding.GetModHandle(BGD_MEDIA_PINGS) == nil then
			BGD_Journal("signaux : mod des images et sons introuvable, non ajouté");
			return;
		end
		GameConfiguration.AddEnabledMods(BGD_MEDIA_PINGS);
		if not DansConfig() then
			BGD_Journal("signaux : AddEnabledMods sans effet, images et sons absents");
			return;
		end
		Network.BroadcastGameConfig();
		BGD_Journal("signaux : images et sons ajoutés à la configuration, lancement");
	end

	-- Network est en lecture seule (« Attempt to modify read-only table ») : la globale Network de
	-- ce script est remplacée par une table qui renvoie tout au vrai Network, sauf LaunchGame. Les
	-- fonctions du salon la lisent à chaque appel. Un bloc rechargé repart du vrai Network.
	if type(Network) == "table" and type(Network.LaunchGame) == "function" then
		local ok, err = pcall(function()
			local vrai = Network.BGD_Vrai or Network;
			local avant = BGD_Protege(Ajouter);
			Network = setmetatable({
				BGD_Vrai = vrai,
				LaunchGame = function(...)
					avant();
					return vrai.LaunchGame(...);
				end,
			}, { __index = vrai });
		end);
		if not ok then BGD_Journal("signaux : Network.LaunchGame non enveloppé : " .. tostring(err)); end
	else
		BGD_Journal("signaux : Network.LaunchGame introuvable, images et sons jamais ajoutés");
	end

	-- Le « Prêt » gardé quand le seul changement de configuration est ce mod.
	if type(SetLocalReady) == "function" then
		local base = SetLocalReady;
		SetLocalReady = function(pret, ...)
			if pret == false and vu ~= nil then
				local maintenant = DansConfig();
				if maintenant ~= vu then
					vu = maintenant;
					BGD_Journal("signaux : « Prêt » gardé (images et sons " .. (maintenant and "ajoutés" or "retirés") .. ")");
					return;
				end
			end
			return base(pret, ...);
		end
	end
	-- Après le gestionnaire de StagingRoom.lua (ajouté avant ce bloc) : l'état vu suit la configuration
	-- même quand le salon est caché et n'appelle pas SetLocalReady.
	if Events ~= nil and LuaEvents ~= nil then
		Events.GameConfigChanged.Add(BGD_Protege(function() vu = DansConfig(); end));
		LuaEvents.HostGame_ShowStagingRoom.Add(BGD_Protege(Retirer));
		LuaEvents.JoiningRoom_ShowStagingRoom.Add(BGD_Protege(function() vu = DansConfig(); end));
	end
end
