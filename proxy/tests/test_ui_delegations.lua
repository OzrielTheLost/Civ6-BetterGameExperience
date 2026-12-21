-- Test hors jeu de src/ui_delegations.lua (délégations des coéquipiers acceptées) :
--   lua proxy/tests/test_ui_delegations.lua [DiplomacyActionView.lua]
-- 1. Le vrai DiplomacyActionView.lua suivi de ui_diplomatie.lua puis du bloc, comme `patch_delegations`
--    après `patch_diplomacy_action_view`, compile (annotations HavokScript retirées) ; le fichier
--    définit OnDiplomacyStatement une fois et l'inscrit dans LateInitialize, appelé après le bloc.
-- 2. Le bloc seul, dans un environnement qui imite l'écran : seule la demande de délégation d'un
--    coéquipier humain reçoit la réponse POSITIVE sans ouvrir l'écran, les déclarations suivantes de la
--    même session aussi ; le reste va à l'écran.
-- 3. Les notifications : seule celle d'une délégation d'un coéquipier humain est activée, à son
--    arrivée puis au début du tour et à la reprise du tour, jusqu'à son retrait, l'acceptation ou la
--    fin de son tour d'arrivée.
-- 4. L'option de partie, lue à chaque demande : décochée ou absente, tout va à l'écran.
-- 5. L'enveloppe est bien ce que LateInitialize inscrit, et un bloc sans OnDiplomacyStatement ne fait rien.

local dir = arg[0]:match("^(.*)[/\\]") or ".";
local function ReadFile(path)
	local f = assert(io.open(path, "rb"));
	local s = f:read("a");
	f:close();
	return s;
end
local BLOCK = ReadFile(dir .. "/../src/ui_delegations.lua");
local DIPLOMATIE = ReadFile(dir .. "/../src/ui_diplomatie.lua");
local failures = 0;
local function Check(cond, what)
	if cond then
		print("ok    " .. what);
	else
		failures = failures + 1;
		print("ECHEC " .. what);
	end
end

-- 1. Le vrai fichier.
local VIEW_PATH = arg[1]
	or [[C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI\Base\Assets\UI\DiplomacyActionView.lua]];
local okRead, view = pcall(ReadFile, VIEW_PATH);
if okRead then
	local _, definitions = view:gsub("\nfunction OnDiplomacyStatement%(", "");
	Check(definitions == 1, "OnDiplomacyStatement défini une fois");
	local inscrit = view:find("Events.DiplomacyStatement.Add%( OnDiplomacyStatement %);");
	local late = view:find("\nfunction LateInitialize%(");
	Check(inscrit ~= nil and late ~= nil and inscrit > late, "inscrit à Events.DiplomacyStatement dans LateInitialize");
	for _, t in ipairs({ "table", "number", "string", "boolean", "object", "userdata", "ifunction", "function" }) do
		view = view:gsub("([%w_%)%]])%s*:%s*" .. t .. "%f[^%w_(]", "%1");
	end
	local chunk, err = load(view .. "\r\n" .. DIPLOMATIE .. "\r\n" .. BLOCK, "@DiplomacyActionView.lua");
	Check(chunk ~= nil, "fichier du jeu suivi des deux blocs : compile " .. tostring(err or ""));
else
	print("absent, partie 1 sautée : " .. VIEW_PATH);
end

-- 2. Le bloc seul.
local function NewEvent()
	local e = { handlers = {} };
	e.Add = function(h) e.handlers[#e.handlers + 1] = h; end
	e.Fire = function(...) for _, h in ipairs(e.handlers) do h(...); end end
	return e;
end

local KEYS = { [10] = "DIPLOMATIC_DELEGATION", [11] = "DECLARE_FRIENDSHIP", [12] = "MAKE_DEAL", [20] = "NONE", [21] = "HUMAN_ACCEPT_DEAL" };
local DELEGATION, AMITIE, ACCORD, NONE, ACCEPTE = 10, 11, 12, 20, 21;
local DIPLOMACY_SESSION, AUTRE_NOTIFICATION = 77, 78;

-- Joueur local 0 (équipe 0) ; 1 humain équipe 0 ; 2 IA équipe 0 ; 3 humain équipe 1.
local function NewEnv(opts)
	opts = opts or {};
	local m = { printed = {}, responses = {}, ecran = {}, activees = {}, notifications = {} };
	local env = setmetatable({}, { __index = _G });
	env.print = function(s) m.printed[#m.printed + 1] = s; end
	m.tour = 4;
	-- L'option de partie BGD_DELEGATIONS_EQUIPE, cochée par défaut.
	m.option = true;
	env.GameConfiguration = { GetValue = function(k) if k == "BGD_DELEGATIONS_EQUIPE" then return m.option; end end };
	env.Game = { GetLocalPlayer = function() return 0; end, GetCurrentGameTurn = function() return m.tour; end };
	local function P(human, team)
		return { IsHuman = function() return human; end, GetTeam = function() return team; end };
	end
	env.Players = { [0] = P(true, 0), [1] = P(true, 0), [2] = P(false, 0), [3] = P(true, 1) };
	env.DiplomacyManager = {
		GetKeyName = function(k)
			if opts.keyError then error("clé illisible"); end
			return KEYS[k];
		end,
		AddResponse = function(session, player, response)
			if opts.responseError then error("réseau"); end
			m.responses[#m.responses + 1] = { session = session, player = player, response = response };
		end,
	};
	env.Events = {
		DiplomacySessionClosed = NewEvent(), DiplomacyStatement = NewEvent(), NotificationAdded = NewEvent(),
		NotificationDismissed = NewEvent(), LocalPlayerTurnBegin = NewEvent(), LocalPlayerTurnUnready = NewEvent(),
	};
	env.NotificationTypes = { DIPLOMACY_SESSION = DIPLOMACY_SESSION };
	env.NotificationManager = {
		Find = function(player, id)
			local n = m.notifications[id];
			return (n ~= nil and n.player == player) and n.objet or nil;
		end,
	};
	if not opts.sansEcran then
		env.OnDiplomacyStatement = function(fromPlayer, toPlayer, kVariants)
			m.ecran[#m.ecran + 1] = { from = fromPlayer, to = toPlayer, session = kVariants and kVariants.SessionID };
		end
	end
	m.env = env;
	return m;
end

local function Load(m)
	local chunk = assert(load(BLOCK, "ui_delegations.lua", "t", m.env));
	chunk();
end

local function Stmt(session, initiator, stype, sub)
	return { SessionID = session, Initiator = initiator, StatementType = stype or DELEGATION, StatementSubType = sub or NONE };
end

-- Une notification de l'environnement m, ajoutée par le jeu (événement NotificationAdded).
local function Notif(m, id, player, values, opts)
	opts = opts or {};
	local objet = {
		GetType = function() return opts.type or DIPLOMACY_SESSION; end,
		GetValue = function(_, k) return values[k]; end,
		Activate = function(_, user)
			if opts.activateError then error("activation"); end
			m.activees[#m.activees + 1] = { id = id, user = user };
		end,
	};
	m.notifications[id] = { player = player, objet = objet };
	m.env.Events.NotificationAdded.Fire(player, id);
end

local function Demande(session, from, to, initiator, stype)
	return { SessionID = session, FromPlayer = from, ToPlayer = to, Initiator = initiator, StatementType = stype or DELEGATION };
end

do
	local m = NewEnv();
	Load(m);
	local S = m.env.OnDiplomacyStatement;
	S(1, 0, Stmt(7, 1));
	Check(#m.responses == 1 and m.responses[1].session == 7 and m.responses[1].player == 0
		and m.responses[1].response == "POSITIVE", "coéquipier humain : réponse POSITIVE du joueur local");
	Check(#m.ecran == 0, "coéquipier humain : écran pas ouvert");
	Check(m.printed[1] == "BGD délégations : délégation du coéquipier 1 acceptée (session 7)", "journal de l'acceptation");

	-- Les déclarations suivantes de la session (réponse du joueur local, accusé du coéquipier).
	S(0, 1, Stmt(7, 1, DELEGATION, ACCEPTE));
	S(1, 0, Stmt(7, 1, DELEGATION, ACCEPTE));
	Check(#m.ecran == 0 and #m.responses == 1, "suite de la session acceptée : ni écran ni nouvelle réponse");

	-- Session fermée : son numéro redonné à une autre demande va à l'écran.
	m.env.Events.DiplomacySessionClosed.Fire(7);
	S(3, 0, Stmt(7, 3, AMITIE));
	Check(#m.ecran == 1 and m.ecran[1].session == 7 and #m.responses == 1, "session fermée oubliée : numéro réutilisé à l'écran");

	local cas = {
		{ "IA de l'équipe", 2, 0, Stmt(8, 2) },
		{ "humain d'une autre équipe", 3, 0, Stmt(9, 3) },
		{ "autre déclaration d'un coéquipier", 1, 0, Stmt(10, 1, AMITIE) },
		{ "délégation avec un sous-type", 1, 0, Stmt(11, 1, DELEGATION, ACCEPTE) },
		{ "délégation que le joueur local envoie", 0, 1, Stmt(12, 0) },
		{ "délégation lancée par un autre joueur", 1, 0, Stmt(13, 3) },
	};
	for _, c in ipairs(cas) do
		local avant = #m.ecran;
		S(c[2], c[3], c[4]);
		Check(#m.ecran == avant + 1 and m.ecran[#m.ecran].session == c[4].SessionID and #m.responses == 1, c[1] .. " : écran");
	end
	S(1, 0, nil);
	Check(#m.ecran == #cas + 2 and m.ecran[#m.ecran].session == nil, "sans variantes : écran, sans erreur");
end

do
	local m = NewEnv({ responseError = true });
	Load(m);
	m.env.OnDiplomacyStatement(1, 0, Stmt(7, 1));
	Check(#m.ecran == 1 and m.printed[1]:find("^BGD délégations : réponse en échec, demande laissée à l'écran : ") ~= nil,
		"réponse en échec : écran, journal");
	m.env.OnDiplomacyStatement(1, 0, Stmt(7, 1, DELEGATION, ACCEPTE));
	Check(#m.ecran == 2, "réponse en échec : session pas retenue");
end

do
	local m = NewEnv({ keyError = true });
	Load(m);
	m.env.OnDiplomacyStatement(1, 0, Stmt(7, 1));
	Check(#m.ecran == 1 and #m.responses == 0 and m.printed[1]:find("^BGD délégations : demande laissée à l'écran : ") ~= nil,
		"erreur du test : écran, journal");
end

-- 3. Les notifications.
do
	local m = NewEnv();
	Load(m);
	Notif(m, 19, 0, Demande(5, 1, 0, 1));
	Check(#m.activees == 1 and m.activees[1].id == 19 and m.activees[1].user == true,
		"demande d'un coéquipier humain : notification activée comme par un clic");
	Check(m.printed[1] == "BGD délégations : demande du coéquipier 1 ouverte (notification 19)", "journal de l'ouverture");

	local ignorees = {
		{ "notification d'un autre joueur", 30, 1, Demande(6, 1, 0, 1) },
		{ "délégation acceptée (notification de l'envoyeur)", 31, 0, Demande(7, 1, 0, 0) },
		{ "accord d'un coéquipier", 32, 0, Demande(8, 1, 0, 1, ACCORD) },
		{ "délégation de l'IA de l'équipe", 33, 0, Demande(9, 2, 0, 2) },
		{ "délégation d'un humain d'une autre équipe", 34, 0, Demande(10, 3, 0, 3) },
		{ "notification d'un autre type", 35, 0, Demande(11, 1, 0, 1), { type = AUTRE_NOTIFICATION } },
	};
	for _, c in ipairs(ignorees) do
		Notif(m, c[2], c[3], c[4], c[5]);
		Check(#m.activees == 1, c[1] .. " : pas activée");
	end

	-- Activée après la fin du tour, elle n'a rien fait : réactivée au début du tour et à la reprise.
	m.env.Events.LocalPlayerTurnBegin.Fire();
	m.env.Events.LocalPlayerTurnUnready.Fire();
	Check(#m.activees == 3 and m.activees[2].id == 19 and m.activees[3].id == 19,
		"en attente : réactivée au début du tour et à la reprise du tour, elle seule");

	-- La déclaration arrive : acceptée, la notification n'est plus réactivée.
	m.env.OnDiplomacyStatement(1, 0, Stmt(5, 1));
	m.env.Events.LocalPlayerTurnBegin.Fire();
	Check(#m.responses == 1 and #m.activees == 3, "session acceptée : notification plus réactivée");

	-- Arrivée à un tour passé : plus réactivée (la session de l'envoyeur est fermée), notification laissée.
	Notif(m, 22, 0, Demande(14, 1, 0, 1));
	m.tour = 5;
	m.env.Events.LocalPlayerTurnBegin.Fire();
	m.env.Events.LocalPlayerTurnUnready.Fire();
	m.tour = 4;
	m.env.Events.LocalPlayerTurnBegin.Fire();
	Check(#m.activees == 4 and m.activees[4].id == 22, "demande d'un tour passé : plus réactivée, même revenu à son tour");

	-- Retirée par le jeu, ou introuvable : oubliée.
	Notif(m, 20, 0, Demande(12, 1, 0, 1));
	m.env.Events.NotificationDismissed.Fire(0, 20);
	Notif(m, 21, 0, Demande(13, 1, 0, 1));
	m.notifications[21] = nil;
	m.env.Events.LocalPlayerTurnBegin.Fire();
	m.notifications[21] = { player = 0, objet = m.notifications[19].objet };
	m.env.Events.LocalPlayerTurnBegin.Fire();
	Check(#m.activees == 6, "notification retirée ou introuvable : plus réactivée");
end

do
	local m = NewEnv();
	Load(m);
	Notif(m, 19, 0, Demande(5, 1, 0, 1), { activateError = true });
	Check(#m.activees == 0 and m.printed[#m.printed]:find("^BGD délégations : notification 19 laissée : ") ~= nil,
		"activation en échec : journal");
	m.env.Events.LocalPlayerTurnBegin.Fire();
	m.env.Events.LocalPlayerTurnBegin.Fire();
	local _, n = table.concat(m.printed, "\n"):gsub("notification 19 laissée", "");
	Check(n == 2, "activation en échec au début du tour : notification laissée une fois pour toutes");
end

-- 4. L'option de partie.
do
	local m = NewEnv();
	Load(m);
	for _, v in ipairs({ false, 0, "absente" }) do
		if v == "absente" then m.option = nil; else m.option = v; end
		local ecran, activees = #m.ecran, #m.activees;
		Notif(m, 40, 0, Demande(20, 1, 0, 1));
		m.env.OnDiplomacyStatement(1, 0, Stmt(20, 1));
		Check(#m.responses == 0 and #m.activees == activees and #m.ecran == ecran + 1,
			"option " .. tostring(v) .. " : notification laissée, écran ouvert");
	end
	-- Même session du jeu, partie suivante : l'option est relue.
	m.option = 1;
	Notif(m, 41, 0, Demande(21, 1, 0, 1));
	m.env.OnDiplomacyStatement(1, 0, Stmt(21, 1));
	Check(#m.responses == 1 and #m.activees == 1, "option 1 : acceptée");
end

-- 5. Ce que LateInitialize inscrit, et un fichier sans OnDiplomacyStatement.
do
	local m = NewEnv();
	local env = m.env;
	env.LateInitialize = function() env.Events.DiplomacyStatement.Add(env.OnDiplomacyStatement); end
	Load(m);
	env.LateInitialize();
	env.Events.DiplomacyStatement.Fire(1, 0, Stmt(7, 1));
	Check(#m.responses == 1 and #m.ecran == 0, "l'événement passe par l'enveloppe inscrite par LateInitialize");
end

do
	local m = NewEnv({ sansEcran = true });
	local ok, err = pcall(Load, m);
	Check(ok and m.env.OnDiplomacyStatement == nil and #m.env.Events.DiplomacySessionClosed.handlers == 0
		and #m.env.Events.NotificationAdded.handlers == 0 and #m.env.Events.LocalPlayerTurnBegin.handlers == 0,
		"sans OnDiplomacyStatement : rien de posé " .. tostring(err or ""));
end

print(failures == 0 and "tout est bon" or (failures .. " échec(s)"));
os.exit(failures == 0 and 0 or 1);
