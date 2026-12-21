-- Out-of-game test of the absent-player block of src/partie.lua: once every connected human has
-- ended its turn, the host ends the turn of each player who is not connected.
--   lua startup_proxy/tests/test_partie.lua
local function ReadFile(path)
	local f = assert(io.open(path, "rb"));
	local s = f:read("a");
	f:close();
	return s;
end

local dir = (arg and arg[0] or ""):match("^(.*)[/\\]") or ".";
local SOURCE = ReadFile(dir .. "/../src/partie.lua");

local failures = 0;
local function Expect(name, ok)
	print((ok and "ok      " or "FAIL    ") .. name);
	if not ok then failures = failures + 1; end
end

-- A network game hosted by `host`; `players`: id -> { connected, active }, changed by the test.
-- Only the native function of the absent-player block exists, so the other blocks stay off.
local function NewGame(host, players)
	local game = { turn = 1, sent = {}, handlers = {} };
	local Events = setmetatable({}, { __index = function(t, name)
		local event = { Add = function(f)
			game.handlers[name] = game.handlers[name] or {};
			table.insert(game.handlers[name], f);
		end };
		rawset(t, name, event);
		return event;
	end });
	local ids = {};
	for id in pairs(players) do table.insert(ids, id); end
	table.sort(ids);
	local env = {
		pcall = pcall, tostring = tostring, tonumber = tonumber, type = type, ipairs = ipairs, pairs = pairs,
		string = string, table = table, os = os,
		Events = Events,
		SlotStatus = { SS_TAKEN = 1 },
		GameConfiguration = {
			IsNetworkMultiplayer = function() return true; end,
			IsPlayByCloud = function() return false; end,
			IsPaused = function() return false; end,
		},
		Network = {
			GetLocalPlayerID = function() return host; end,
			GetGameHostPlayerID = function() return host; end,
			IsGameHost = function() return true; end,
			IsPlayerConnected = function(id) return players[id].connected; end,
		},
		Game = { GetCurrentGameTurn = function() return game.turn; end },
		PlayerManager = { GetAliveMajorIDs = function() return ids; end },
		PlayerConfigurations = {},
		Players = {},
		Civ6Proxy_Journal = function() end,
		-- Records the end; the game applies it later (the test sets `active`).
		Civ6Proxy_EndTurnFor = function(id)
			table.insert(game.sent, id);
			return players[id].active and 1 or 0;
		end,
	};
	for id, p in pairs(players) do
		env.PlayerConfigurations[id] = { GetSlotStatus = function() return 1; end };
		env.Players[id] = { IsTurnActive = function() return p.active; end, IsAlive = function() return p.dead ~= true; end };
	end
	assert(load(SOURCE, "@partie.lua", "t", env))();
	function game.Fire(name, ...)
		for _, f in ipairs(game.handlers[name] or {}) do f(...); end
	end
	return game;
end

-- Host 0, player 1 not connected, two game turns.
do
	local players = { [0] = { connected = true, active = true }, [1] = { connected = false, active = true } };
	local game = NewGame(0, players);
	game.turn = 100;
	players[0].active = false;
	game.Fire("PlayerTurnDeactivated", 0);
	Expect("the host ends the absent player's turn", #game.sent == 1 and game.sent[1] == 1);
	game.Fire("GameCoreEventPublishComplete");
	game.Fire("GameCoreEventPublishComplete");
	Expect("its end is sent once while the game applies it", #game.sent == 1);
	players[1].active = false;
	game.Fire("PlayerTurnDeactivated", 1);
	game.turn = 101;
	players[0].active, players[1].active = true, true;
	game.Fire("PlayerTurnActivated", 0);
	game.Fire("PlayerTurnActivated", 1);
	game.Fire("GameCoreEventPublishComplete");
	Expect("nothing while the host plays", #game.sent == 1);
	players[0].active = false;
	game.Fire("PlayerTurnDeactivated", 0);
	Expect("the next turn's is ended too", #game.sent == 2 and game.sent[2] == 1);
end

-- BGE-56BC04, host 0, player 1 not connected: at turn 101 the host ended player 1's turn, then the
-- World Congress segment of the same game turn made both players' turns active again. Once the host
-- had voted, the game waited for player 1. Both changes came in the same second; here the events
-- come after both, the order that leaves Lua the least to see.
do
	local players = { [0] = { connected = true, active = true }, [1] = { connected = false, active = true } };
	local game = NewGame(0, players);
	game.turn = 101;
	players[0].active = false;
	game.Fire("PlayerTurnDeactivated", 0);
	Expect("turn 101: the absent player's turn is ended", #game.sent == 1 and game.sent[1] == 1);
	players[1].active = false;
	players[0].active, players[1].active = true, true;
	game.Fire("PlayerTurnDeactivated", 1);
	game.Fire("PlayerTurnActivated", 0);
	game.Fire("PlayerTurnActivated", 1);
	game.Fire("GameCoreEventPublishComplete");
	Expect("World Congress: nothing while the host votes", #game.sent == 1);
	players[0].active = false;
	game.Fire("PlayerTurnDeactivated", 0);
	Expect("World Congress: the absent player's turn is ended too", #game.sent == 2 and game.sent[2] == 1);
	game.Fire("GameCoreEventPublishComplete");
	Expect("World Congress: and only once", #game.sent <= 2);
end

-- Compact sync block: the players that announce this machine's version under their own Steam ID,
-- in a network game with POL on. Only TurnBegin is fired: no other block listens to it here.
do
	local sent, handlers, pol, partis, isHost, written = {}, {}, 1, nil, false, {};
	local Events = setmetatable({}, { __index = function(t, name)
		local event = { Add = function(f)
			handlers[name] = handlers[name] or {};
			table.insert(handlers[name], f);
		end };
		rawset(t, name, event);
		return event;
	end });
	-- id -> announced version, Steam ID, connected, compact protocol (nil: "1#" and the token of
	-- the announcement, false: none, a string: that one).
	local players = {
		[0] = { announce = "9.9.9@tok#Me~111", steam = "111", connected = true },
		[1] = { announce = "9.9.9@tok#Ann~222", steam = "222", connected = true },
		[2] = { announce = "9.9.8@tok#Bob~333", steam = "333", connected = true },
		[3] = { announce = "9.9.9@tok#Cat~999", steam = "444", connected = true },
		[4] = { announce = "9.9.9@tok#Dan~555", steam = "555", connected = false },
		[5] = { steam = "666", connected = true },
		[6] = { announce = "9.9.9@tok#Fay~777", steam = "777", connected = true, compact = "1#Old~777" },
		[7] = { announce = "9.9.9@tok#Gus~888", steam = "888", connected = true, compact = "2#Gus~888" },
	};
	local env = {
		pcall = pcall, tostring = tostring, tonumber = tonumber, type = type, ipairs = ipairs, pairs = pairs,
		string = string, table = table, os = os,
		Events = Events,
		GameConfiguration = {
			IsNetworkMultiplayer = function() return true; end,
			IsPlayByCloud = function() return false; end,
			GetMultiplayerPlayerIDs = function() return { 0, 1, 2, 3, 4, 5, 6, 7 }; end,
		},
		Network = {
			GetLocalPlayerID = function() return 0; end,
			GetGameHostPlayerID = function() return 1; end,
			IsGameHost = function() return isHost; end,
			IsPlayerConnected = function(id) return players[id].connected; end,
			BroadcastPlayerInfo = function() written.sent = (written.sent or 0) + 1; end,
		},
		PlayerConfigurations = {},
		Civ6Proxy_Journal = function() end,
		Civ6Proxy_PolActifs = function() return pol; end,
		Civ6Proxy_SynchroCompacte = function(ids) table.insert(sent, ids); end,
	};
	for id, p in pairs(players) do
		env.PlayerConfigurations[id] = {
			GetValue = function(_, key)
				if key == "BGD_VERSION" then return p.announce; end
				if key == "BGD_PARTIS" and id == 1 then return partis; end
				if key == "BGD_PARTIS" and id == 0 then return written.list; end
				if key == "BGD_SYNCHRO_COMPACTE" then
					if p.compact == false then return nil; end
					return p.compact or (p.announce and ("1#" .. p.announce:match("#(.*)$")));
				end
			end,
			SetValue = function(_, key, value)
				if key == "BGD_PARTIS" and id == 0 then written.list = value; end
			end,
			GetNetworkIdentifer = function() return p.steam; end,
		};
	end
	assert(load(SOURCE, "@partie.lua", "t", env))();
	local function Leave(id)
		for _, f in ipairs(handlers.MultiplayerPrePlayerDisconnected or {}) do f(id); end
	end
	local function Turn()
		for _, f in ipairs(handlers.TurnBegin or {}) do f(); end
	end
	Turn();
	Expect("compact sync: only the player with this version under its own identity", sent[1] == "1");
	Turn();
	Expect("compact sync: no call when nothing changed", #sent == 1);
	players[2].announce = "9.9.9@tok#Bob~333";
	Turn();
	Expect("compact sync: a player who updates is added", sent[2] == "1,2");
	-- The host noted player 2 leaving with this announcement: back with it, maybe on the stock game.
	partis = "2=Bob~333";
	Turn();
	Expect("compact sync: a player back with the announcement they left with is not counted", sent[3] == "1");
	players[2].announce = "9.9.9@tok#Bob2~333";
	Turn();
	Expect("compact sync: counted again with a new announcement", sent[4] == "1,2");
	-- Same version, no compact protocol: a build without it, or hooks not in.
	players[1].compact = false;
	Turn();
	Expect("compact sync: a player of this version without the protocol is not counted", sent[5] == "2");
	players[1].compact = nil;
	Turn();
	Expect("compact sync: counted again with the protocol", sent[6] == "1,2");
	players[0].compact = false;
	Turn();
	Expect("compact sync: nobody when this machine has no protocol", sent[7] == "");
	players[0].compact = nil;
	Turn();
	Expect("compact sync: back with the protocol here", sent[8] == "1,2");
	pol = 0;
	Turn();
	Expect("compact sync: nobody with POL off", sent[9] == "");
	pol = 1;
	Turn();
	-- This machine saw player 1 leave: back with the same announcement, then with a new one.
	Leave(1);
	Expect("compact sync: a player seen leaving is not counted with the same announcement", sent[11] == "2");
	Expect("compact sync: only the host writes the list", written.list == nil);
	players[1].announce = "9.9.9@tok#Ann2~222";
	Turn();
	Expect("compact sync: counted again once announced anew", sent[12] == "1,2");
	-- The host keeps the list in its configuration: one entry per seat, the last announcement.
	isHost = true;
	Leave(1);
	Leave(2);
	players[2].announce = "9.9.9@tok#Bob3~333";
	Leave(2);
	Expect("compact sync: the host's list (" .. tostring(written.list) .. ")",
		written.list == "2=Bob3~333,1=Ann2~222" and written.sent == 3);
	Leave(5);
	Expect("compact sync: a player without an announcement is not listed", written.sent == 3);
end

print(failures == 0 and "all passed" or (failures .. " failure(s)"));
os.exit(failures == 0 and 0 or 1);
