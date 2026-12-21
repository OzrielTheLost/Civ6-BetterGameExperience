-- ===========================================================================
-- Civ6RolloverProxy (src/ui_delegations.lua), ajouté par le proxy à la fin de DiplomacyActionView.lua
-- (inclus par XP1, XP2, MPH et BSM), après ui_diplomatie.lua : si l'hôte a coché l'option de partie
-- « Accept teammates' delegations (BGE) » (BGD_DELEGATIONS_EQUIPE, startup_proxy/src/option_partie.lua,
-- cochée par défaut), une délégation envoyée par un coéquipier humain est acceptée sans ouvrir l'écran
-- du dirigeant.
-- La demande d'un humain attend dans une notification DIPLOMACY_SESSION (« Délégation diplomatique en
-- attente ») : ses valeurs SessionID, FromPlayer, ToPlayer, Initiator et StatementType disent qui
-- l'envoie et ce qu'elle est. Le clic sur la notification (pNotification:Activate(true),
-- NotificationPanel.lua) fait envoyer par le jeu la déclaration (Events.DiplomacyStatement : type
-- DIPLOMATIC_DELEGATION, sous-type NONE), sur laquelle OnDiplomacyStatement ouvre l'écran.
-- Ici :
--   1. la notification d'une délégation d'un coéquipier humain est activée dès son arrivée, comme par
--      un clic. Activée quand le joueur a fini son tour, elle ne fait rien : elle est réactivée quand il
--      le reprend, ou au début de son tour si elle est arrivée avant. Une demande d'un tour passé n'est
--      plus réactivée : la session de l'envoyeur s'est fermée au passage du tour, et une réponse ne
--      crée plus la délégation. Sa notification reste, comme sans l'option. Répondre sans activer la
--      notification (AddResponse sur sa session) ne fait rien ;
--   2. sur la déclaration, on répond comme le bouton Accepter (CHOICE_POSITIVE,
--      OnSelectConversationDiplomacyStatement) : DiplomacyManager.AddResponse(session, joueur local,
--      "POSITIVE"), sans ouvrir l'écran. Les déclarations qui suivent dans la même session ne l'ouvrent
--      pas non plus ; une session fermée est oubliée (le jeu redonne son numéro).
-- L'option voyage dans la configuration de partie, la même pour tous : chaque machine qui a BGE répond
-- pour son joueur, et la réponse part sur le réseau comme un clic. Un joueur sans BGE clique comme
-- avant ; les correctifs POL ne sont pas nécessaires. Option absente (hôte sans cette option, partie
-- hors réseau) ou décochée : rien n'est accepté d'office. Une délégation d'une IA ou d'un autre camp, et
-- toute autre demande d'un coéquipier (accord…), attendent le clic et ouvrent l'écran comme avant.
-- OnDiplomacyStatement n'est défini que dans ce fichier (XP1, XP2 ne le remplacent pas) et LateInitialize
-- l'inscrit à Events.DiplomacyStatement après ce bloc (OnInit) : c'est l'enveloppe qui est inscrite.
-- Dans une fonction : les locales du bloc ne comptent pas dans les registres du fichier.
-- ===========================================================================
(function()
	local BGD_Declaration = OnDiplomacyStatement;
	if BGD_Declaration == nil then
		return;
	end
	-- Sessions acceptées ici, jusqu'à leur fermeture.
	local acceptees = {};
	-- Notifications de demandes à activer (numéro -> { session, tour d'arrivée }), jusqu'à leur retrait.
	local enAttente = {};

	-- Lue à chaque demande, jamais retenue : la partie suivante peut avoir l'autre choix.
	local function OptionCochee()
		local v = GameConfiguration.GetValue("BGD_DELEGATIONS_EQUIPE");
		return v == true or v == 1;
	end

	local function DUnCoequipier(fromPlayer, toPlayer, initiator, statementType)
		local localPlayer = Game.GetLocalPlayer();
		if toPlayer ~= localPlayer or fromPlayer == localPlayer or initiator ~= fromPlayer then
			return false;
		end
		if DiplomacyManager.GetKeyName(statementType) ~= "DIPLOMATIC_DELEGATION" then
			return false;
		end
		local envoyeur = Players[fromPlayer];
		local joueur = Players[toPlayer];
		return envoyeur ~= nil and joueur ~= nil and envoyeur:IsHuman()
			and envoyeur:GetTeam() == joueur:GetTeam() and OptionCochee();
	end

	local function DeclarationDUnCoequipier(fromPlayer, toPlayer, kVariants)
		return DiplomacyManager.GetKeyName(kVariants.StatementSubType) == "NONE"
			and DUnCoequipier(fromPlayer, toPlayer, kVariants.Initiator, kVariants.StatementType);
	end

	OnDiplomacyStatement = function(fromPlayer, toPlayer, kVariants)
		local session = kVariants ~= nil and kVariants.SessionID or nil;
		if session == nil then
			return BGD_Declaration(fromPlayer, toPlayer, kVariants);
		end
		if acceptees[session] then
			return;
		end
		local ok, coequipier = pcall(DeclarationDUnCoequipier, fromPlayer, toPlayer, kVariants);
		if not ok then
			print("BGD délégations : demande laissée à l'écran : " .. tostring(coequipier));
		elseif coequipier then
			local okReponse, err = pcall(DiplomacyManager.AddResponse, session, toPlayer, "POSITIVE");
			if okReponse then
				acceptees[session] = true;
				for id, attente in pairs(enAttente) do
					if attente.session == session then
						enAttente[id] = nil;
					end
				end
				print("BGD délégations : délégation du coéquipier " .. tostring(fromPlayer) .. " acceptée (session "
					.. tostring(session) .. ")");
				return;
			end
			print("BGD délégations : réponse en échec, demande laissée à l'écran : " .. tostring(err));
		end
		return BGD_Declaration(fromPlayer, toPlayer, kVariants);
	end

	local function Activer(notificationID)
		local n = NotificationManager.Find(Game.GetLocalPlayer(), notificationID);
		if n == nil then
			enAttente[notificationID] = nil;
			return;
		end
		n:Activate(true);
	end

	local function ActiverEnAttente()
		local tour = Game.GetCurrentGameTurn();
		for id, attente in pairs(enAttente) do
			if attente.tour ~= tour then
				enAttente[id] = nil;
			else
				local ok, err = pcall(Activer, id);
				if not ok then
					enAttente[id] = nil;
					print("BGD délégations : notification " .. tostring(id) .. " laissée : " .. tostring(err));
				end
			end
		end
	end

	local function NotificationAjoutee(playerID, notificationID)
		local localPlayer = Game.GetLocalPlayer();
		if playerID ~= localPlayer then
			return;
		end
		local n = NotificationManager.Find(playerID, notificationID);
		if n == nil or n:GetType() ~= NotificationTypes.DIPLOMACY_SESSION then
			return;
		end
		local fromPlayer = n:GetValue("FromPlayer");
		if not DUnCoequipier(fromPlayer, n:GetValue("ToPlayer"), n:GetValue("Initiator"), n:GetValue("StatementType")) then
			return;
		end
		enAttente[notificationID] = { session = n:GetValue("SessionID"), tour = Game.GetCurrentGameTurn() };
		print("BGD délégations : demande du coéquipier " .. tostring(fromPlayer) .. " ouverte (notification "
			.. tostring(notificationID) .. ")");
		Activer(notificationID);
	end

	Events.NotificationAdded.Add(function(playerID, notificationID)
		local ok, err = pcall(NotificationAjoutee, playerID, notificationID);
		if not ok then
			print("BGD délégations : notification " .. tostring(notificationID) .. " laissée : " .. tostring(err));
		end
	end);
	Events.NotificationDismissed.Add(function(playerID, notificationID)
		if playerID == Game.GetLocalPlayer() then
			enAttente[notificationID] = nil;
		end
	end);
	Events.LocalPlayerTurnBegin.Add(ActiverEnAttente);
	Events.LocalPlayerTurnUnready.Add(ActiverEnAttente);
	Events.DiplomacySessionClosed.Add(function(sessionID)
		acceptees[sessionID] = nil;
	end);
end)();
