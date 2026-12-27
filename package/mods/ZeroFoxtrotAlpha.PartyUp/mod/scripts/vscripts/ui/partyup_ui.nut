untyped
// Where the party goes: the leader shares the server they're on, and members follow. Also the
// ready check, getting back into a match, and the Party buttons on the game's own menus.

global function PartyUp_UIInit
global function PartyUp_OpenPartyPage
global function PartyUp_OpenInvitePage
global function PartyUp_QuickInvite
global function PartyUp_SwitchTeams
global function PartyUp_CanRejoinLeader
global function PartyUp_LeaderRejoinLabel
global function PartyUp_RejoinMatch
global function PartyUp_FollowAgain
global function PartyUp_WaitingForReady
global function PartyUp_ShowNotReady
global function PartyUp_ShowNotReadyList
global function PartyUp_RejoinNotReady
global function PartyUp_ClearMatchMembers
global function PartyUp_HostNotReady
global function PartyUp_HostsAgain
global function PartyUp_IsFollower
global function PartyUp_ShowLeaderOnly
global function PartyUp_ReadyCount
global function PartyUp_ShownMember
global function PartyUp_ShownGuest
global function PartyUp_LobbyPartyLabel
global function PartyUp_LobbyStatus
global function PartyUp_JoinStatus
global function PartyUp_RequestServers
global function PartyUp_IsJoining
global function PartyUp_IsBehind
global function PartyUp_Arrive
global function PartyUp_JoinServer
global function PartyUp_JoinServerWith
global function PartyUp_ShowJoinProblem
global function PartyUp_ErrorDialogText
global function PartyUp_PrefetchServers

const float THINK_INTERVAL = 0.5
const float LOADOUTS_WAIT = 1.5
const float FOLLOW_RETRY_COOLDOWN = 30.0
const float HOSTED_RETRY_COOLDOWN = 5.0 // private matches: the usual failure is a slow first connect
const float JOIN_SETTLE = 4.0 // public servers: let the leader finish signing in before we try
const float WAIT_CHECK = 12.0 // waiting for a slot: how often to look
const int FOLLOW_MAX_TRIES = 3
// Out of the leader's server: wait this long for the game's error box. None means the player left.
const float DROP_DECIDE_TIME = 6.0
const float PUBLISH_SETTLE_PUBLIC = 5.0 // leader on a public server: share it after this long
const float PUBLISH_SETTLE = 2.0      // leader: a server must stay the same this long before it's shared
const float STRAY_TIME = 1.0           // leader: hosting, but on another server for this long
const float LEADER_CHANGE_HOLD = 3.0  // member: wait this long after a new leader takes over
const float LEADER_REJOIN_WINDOW = 900.0  // leader: offer the last match for 15 minutes after leaving it

struct
{
	string lastPublished = "\x01"
	string joining = ""
	string failedServer = ""
	float retryAfter = 0.0
	bool steamErrorShown = false
	// Shown at the top of the lobby, where the game shows its own searching status: joining a
	// server or waiting for one, or else who the party is waiting for.
	string joinStatus = ""
	string partyStatus = ""
	bool waitingForSlot = false

	// leader: debounce loading screens
	string pendingServer = "\x01"
	float pendingSince = 0.0
	// leader: the name of our own private match while we host it
	string hostedName = ""
	// leader: hosting, but on somebody else's server since then
	float strayAt = -1.0
	// leader: the exact server (ID from the server list) for the current server name
	string idServer = ""
	string resolvedId = ""
	bool resolving = false

	// member: don't pull people back to a server they left, or chase a stale one
	string onServer = ""
	// member: when the leader's shared server last changed, to give them a moment to get in
	string lastTarget = ""
	float targetSince = 0.0
	// member: out of the leader's server, deciding whether we left or were dropped
	string dropTarget = ""
	float dropAt = 0.0
	bool hasPause = false
	string pausedFor = ""
	// The pause is because the player left the leader's match on purpose: it outlasts the
	// leader re-hosting it, until the player readies up or uses Rejoin.
	bool pauseVoluntary = false
	string lastLeader = ""
	bool holding = false
	float holdUntil = 0.0
	table failCount = {}
	bool followed = true
	// Told that we're not following while AFK, once per server.
	string afkTold = ""

	// leader: members who haven't readied up (the lobby locks Server Browser and Private Match)
	array<string> notReady = []
	// In a party but not its leader: the lobby locks Server Browser and Private Match.
	bool follower = false
	// The lobby's Party button: "Party", or "Party  (2/3 Ready)" while getting ready.
	string lobbyLabel = ""
	// leader: who was in the party during our last hosted match. Rejoining it doesn't make them
	// ready up again; only people who joined the party since have to.
	array<string> matchMembers = []

	// leader: the last match we were in, so we can get back to it (and take the party along)
	string lastMatch = ""
	string lastMatchId = ""
	bool lastMatchHosted = false
	float lastMatchSeen = -9999.0
	float quickInviteAt = -9999.0
	// A server list asked for ahead of time, good for one use.
	bool prefetched = false
	float prefetchedAt = 0.0
	var inviteMisses = 0
} file

void function PartyUp_UIInit()
{
	if ( PartyUp_IsSeat() )
	{
		PartyUp_SeatInit() // a hidden copy for split screen has no party
		return
	}
	file.lobbyLabel = Localize( "#PU_PARTY" )
	// Prompts written out by hand: Northstar's PrependControllerPrompts only supports X and Y.
	PartyUp_AddPartyFooter( "MainMenu" )
	AddMenuFooterOption( GetMenu( "InGameMPMenu" ), BUTTON_X, Localize( "#PU_UI_X_BUTTON_PARTY" ), Localize( "#PU_PARTY" ), PartyUp_OpenPartyPage )

	// The private match lobby and its map, mode and settings screens.
	PartyUp_AddPartyFooter( "PrivateLobbyMenu" )
	AddMenuFooterOption( GetMenu( "PrivateLobbyMenu" ), BUTTON_SHOULDER_LEFT, Localize( "#PU_UI_L_SHOULDER_INVITE_FRIENDS" ), Localize( "#PU_INVITE_FRIENDS" ), PartyUp_QuickInvite )
	PartyUp_AddPartyFooter( "MapsMenu" )
	PartyUp_AddPartyFooter( "ModesMenu" )
	PartyUp_AddPartyFooter( "CustomMatchSettingsCategoryMenu" )
	PartyUp_AddPartyFooter( "CustomMatchSettingsMenu" )

	// Switch Teams does nothing in modes without two teams, so ours says why.
	foreach ( InputDef option in uiGlobal.menuData[ GetMenu( "PrivateLobbyMenu" ) ].footerData )
	{
		if ( option.activateFunc == PCSwitchTeamsButton_Activate )
			option.activateFunc = PartyUp_SwitchTeams
	}

	foreach ( panel in GetElementsByClassname( GetMenu( "ModesMenu" ), "ModeSelectorPanel" ) )
		AddEventHandlerToButton( panel, "BtnMode", UIE_CLICK, PartyUp_ModeClicked )

	PartyUp_KeysInit()
	PartyUp_KeyboardInit()
	PartyUp_PagesInit()
	PU_Command( "WAIT", "0" ) // in case the menus restarted while we were waiting
	PartyUp_SyncResume()
	PartyUp_SplitInit()
	thread PartyUp_Think()
}

void function PartyUp_AddPartyFooter( string name )
{
	if ( name in uiGlobal.menus )
		AddMenuFooterOption( GetMenu( name ), BUTTON_BACK, Localize( "#PU_UI_BACK_PARTY" ), Localize( "#PU_PARTY" ), PartyUp_OpenPartyPage )
}

void function PartyUp_OpenPartyPage( var button )
{
	AdvanceMenu( GetMenu( "PartyUpHubMenu" ) )
}

void function PartyUp_OpenInvitePage( var button )
{
	AdvanceMenu( GetMenu( PU_Complete() ? "PartyUpInviteMenu" : "PartyUpHubMenu" ) )
}

// Invite Friends outside the Party page: Steam's own friend picker, right over the menu. The Party
// page has the full list, and that's also what opens here if Steam's can't, or would show names in
// Streamer Mode.
void function PartyUp_QuickInvite( var button )
{
	if ( PartyUp_GetStatus().steam != true || GetConVarBool( "party_streamer" ) )
	{
		PartyUp_OpenInvitePage( null )
		return
	}
	file.quickInviteAt = Time()
	PU_Command( "STEAMINVITE" )
}

void function PartyUp_QuickInviteThink( table st )
{
	if ( st.inviteMisses == file.inviteMisses )
		return
	file.inviteMisses = st.inviteMisses
	if ( Time() - file.quickInviteAt < 20.0 && uiGlobal.activeMenu != null )
		PartyUp_OpenPage( "PartyUpInviteMenu" )
}

// Northstar greys out the modes that aren't finished, and clicking one does nothing. Say why. PartyUp's
// own Frontier Defense opens those up, but only for whoever hosts.
void function PartyUp_ModeClicked( var button )
{
	if ( !Hud_IsLocked( button ) )
		return
	string shown = Hud_GetUTF8Text( Hud_GetChild( GetMenu( "ModesMenu" ), "NextModeName" ) ).tolower()
	bool frontier = false
	array<string> modes = [ "fd_easy", "fd_normal", "fd_hard", "fd_master", "fd_insane" ]
	foreach ( mode in modes )
	{
		string name = GetGameModeDisplayName( mode )
		if ( shown == name.tolower() || shown == Localize( name ).tolower() )
			frontier = true
	}
	DialogData dialogData
	if ( !frontier )
	{
		dialogData.header = Localize( "#PU_UI_THIS_MODE_ISNT_READY_YET" )
		dialogData.message = Localize( "#PU_UI_NORTHSTAR_KEEPS_THIS_MODE_LOCKED" )
	}
	else if ( PartyUp_InOwnMatch() )
	{
		dialogData.header = Localize( "#PU_UI_FRONTIER_DEFENSE_IS_TURNED_OFF" )
		dialogData.message = Localize( "#PU_UI_TURN_ON_PARTYUP_FRONTIER_DEFENSE" )
	}
	else
	{
		dialogData.header = Localize( "#PU_UI_THE_HOST_PICKS_THIS_ONE" )
		dialogData.message = Localize( "#PU_UI_FRONTIER_DEFENSE_RUNS_ON_THE" )
	}
	AddDialogButton( dialogData, "#OK" )
	OpenDialog( dialogData )
}

void function PartyUp_SwitchTeams( var button )
{
	if ( !PartyUp_InPrivateLobby() )
	{
		PU_LocalNotice( Localize( "#PU_UI_YOU_CAN_SWITCH_TEAMS_IN" ) )
		return
	}
	string mode = PrivateMatch_GetSelectedMode()
	if ( GetGamemodeVarOrUseValue( mode, "max_teams", "2" ) == "2" )
	{
		EmitUISound( "Menu_GameSummary_ScreenSlideIn" )
		ClientCommand( "PrivateMatchSwitchTeams" )
		return
	}
	DialogData dialogData
	dialogData.header = Localize( "#PU_UI_NO_TEAMS_TO_SWITCH" )
	dialogData.message = Localize( "#PU_UI_DOESNT_HAVE_TWO_TEAMS_TO", Localize( GetGameModeDisplayName( mode ) ) )
	AddDialogButton( dialogData, "#OK" )
	OpenDialog( dialogData )
}

// ---------------------------------------------------------------- ready up

// How many members have to ready up, and how many have: the leader and anyone AFK don't count.
int[2] function PartyUp_ReadyCount( table st )
{
	int[2] count // ready, needed
	int leader = PartyUp_LeaderIndex( st )
	for ( int i = 0; i < expect array( st.members ).len(); i++ )
	{
		if ( i == leader || PartyUp_ListFlag( st, "afkList", i ) )
			continue
		count[1]++
		if ( PartyUp_ListFlag( st, "readyList", i ) )
			count[0]++
	}
	return count
}

// Kept from the last think, so the lobby can check it every frame without asking again.
void function PartyUp_ReadyThink( table st )
{
	file.notReady = []
	file.follower = st.inParty == true && !st.leader
	file.lobbyLabel = Localize( "#PU_PARTY" )
	file.partyStatus = ""
	if ( !st.inParty )
		return
	if ( st.server == "" )
	{
		int[2] count = PartyUp_ReadyCount( st )
		if ( count[1] > 0 )
		{
			bool all = count[0] == count[1]
			file.lobbyLabel = all ? Localize( "#PU_UI_PARTY_ALL_READY" ) : Localize( "#PU_UI_PARTY_READY", count[0], count[1] )
			if ( st.leader )
				file.partyStatus = all ? Localize( "#PU_UI_YOUR_PARTY_IS_READY" ) : Localize( "#PU_UI_WAITING_FOR_YOUR_PARTY" )
			else
				file.partyStatus = st.meReady ? ( all ? Localize( "#PU_UI_WAITING_FOR_THE_PARTY_LEADER" ) : Localize( "#PU_UI_WAITING_FOR_THE_PARTY" ) ) : Localize( "#PU_UI_READY_UP_ON_THE_PARTY" )
		}
		else
			file.lobbyLabel = Localize( "#PU_UI_PARTY_8", st.peopleCount )
	}
	if ( st.leader )
	{
		foreach ( n in expect array( st.notReady ) )
			file.notReady.append( expect string( n ) )
	}
}

// A member's name for the screen: symbols the menu font can't draw are gone, and Streamer Mode
// hides everyone else's.
string function PartyUp_ShownMember( table st, int index )
{
	array members = expect array( st.members )
	string name = expect string( members[ index ] )
	if ( GetConVarBool( "party_streamer" ) && index != PartyUp_MyIndex( st ) )
		return Localize( "#PU_PILOT_2", ( index + 1 ) )
	string shown = PartyUp_ListText( st, "shown", index )
	return shown == "" ? name : shown
}

// The same for somebody on a couch (an entry of couchList).
string function PartyUp_ShownGuest( table st, table guest )
{
	if ( !GetConVarBool( "party_streamer" ) )
		return expect string( guest.shown )
	return Localize( "#PU_SPLIT_PLAYER", guest.player )
}

// In a party you don't lead: only the leader starts private matches and picks servers.
bool function PartyUp_IsFollower()
{
	return file.follower
}

string function PartyUp_LobbyPartyLabel()
{
	return file.lobbyLabel
}

// For the lobby's own status line: what the party is doing right now, or "".
string function PartyUp_LobbyStatus()
{
	if ( file.joinStatus != "" )
		return file.joinStatus
	// Its long title is in the same place.
	return uiGlobal.activeMenu == GetMenu( "ConnectWithPasswordMenu" ) ? "" : file.partyStatus
}

// Only while we're joining a server, or waiting for a slot on one.
string function PartyUp_JoinStatus()
{
	return file.joinStatus
}

// The pop-up for a member clicking Server Browser or Private Match.
void function PartyUp_ShowLeaderOnly()
{
	DialogData dialogData
	dialogData.header = Localize( "#PU_UI_THE_PARTY_LEADER_STARTS" )
	dialogData.message = Localize( "#PU_UI_YOUR_PARTY_LEADER_PICKS_THE" )
	if ( !PartyUp_GetStatus().meReady )
		AddDialogButton( dialogData, Localize( "#PU_READY_UP" ), PartyUp_DialogReady )
	AddDialogButton( dialogData, "#OK" )
	OpenDialog( dialogData )
}

void function PartyUp_DialogReady()
{
	PU_Command( "READY" )
}

// True when you lead a party and someone hasn't readied up: the lobby greys out Server
// Browser and Private Match until everyone is ready.
bool function PartyUp_WaitingForReady()
{
	return file.notReady.len() > 0
}

// The pop-up for clicking a greyed-out Server Browser or Private Match.
void function PartyUp_ShowNotReady()
{
	PartyUp_ShowNotReadyList( file.notReady, false )
}

string function PartyUp_NotReadyText( array<string> names )
{
	bool streamer = GetConVarBool( "party_streamer" )
	array<string> lines = []
	foreach ( i, n in names )
		lines.append( streamer ? Localize( "#PU_PILOT_2", ( i + 1 ) ) : n )
	return lines.len() == 1 ? Localize( "#PU_UI_IS_NOT_READY", lines[ 0 ] ) : Localize( "#PU_UI_ARE_NOT_READY", PartyUp_JoinList( lines, ", " ) )
}

void function PartyUp_ShowNotReadyList( array<string> names, bool rejoining )
{
	DialogData dialogData
	dialogData.header = Localize( "#PU_UI_NOT_EVERYONE_IS_READY" )
	dialogData.message = PartyUp_NotReadyText( names )
		+ ( rejoining
			? "\n\n" + Localize( "#PU_UI_WHOEVER_WAS_IN_YOUR_LAST" )
			: "\n\n" + Localize( "#PU_UI_YOU_CAN_START_AS_SOON" ) )
	AddDialogButton( dialogData, "#OK" )
	OpenDialog( dialogData )
}

// Leader, going back to the last match: who still has to ready up. Members who were in the party
// then come straight back; anyone who joined it since has to ready up. When it's too long ago,
// it's everyone who isn't ready.
array<string> function PartyUp_RejoinNotReady()
{
	array<string> out = []
	bool rejoin = PartyUp_LastMatchRecent()
	foreach ( n in file.notReady )
	{
		if ( !rejoin || !file.matchMembers.contains( n ) )
			out.append( n )
	}
	return out
}

bool function PartyUp_LastMatchRecent()
{
	return file.lastMatch != "" && Time() - file.lastMatchSeen <= LEADER_REJOIN_WINDOW
}

// A new match that isn't a rejoin: everyone readies up again.
void function PartyUp_ClearMatchMembers()
{
	file.matchMembers = []
}

// Who has to ready up before the leader can host. Our own match that we stopped hosting a moment
// ago is still the same match.
array<string> function PartyUp_HostNotReady()
{
	return PartyUp_HostsAgain() ? PartyUp_RejoinNotReady() : file.notReady
}

bool function PartyUp_HostsAgain()
{
	return PartyUp_InOwnMatch() && file.lastMatchHosted && PartyUp_LastMatchRecent()
}

// Member, the leader is on a server, and we're not on it (nor on our way).
bool function PartyUp_CanRejoinLeader( table st )
{
	return file.joining == "" && PartyUp_IsBehind( st )
}

bool function PartyUp_IsJoining()
{
	return file.joining != ""
}

bool function PartyUp_IsBehind( table st )
{
	if ( !st.inParty || st.leader )
		return false
	string target = expect string( st.server )
	if ( target == "" )
		return false
	if ( PartyUp_LeaderHosts( st ) )
		return !PartyUp_InTheirMatch()
	return !PartyUp_SameServer( PartyUp_CurrentServer(), target )
}

// Leader, back in our own lobby, recently in a match: the Party page's rejoin label, or "".
string function PartyUp_LeaderRejoinLabel( table st )
{
	if ( !st.inParty || !st.leader || file.joining != "" )
		return ""
	if ( !PartyUp_LastMatchRecent() )
		return ""
	if ( PartyUp_InRemoteGame() || st.hostMode != "" )
		return ""
	return file.lastMatchHosted ? Localize( "#PU_UI_HOST_LAST_MATCH_AGAIN" ) : Localize( "#PU_UI_REJOIN_LAST_MATCH" )
}

// The Party page's rejoin button and /p back.
// Member: go to the leader's match. Leader: back to the last match, and the party follows.
void function PartyUp_RejoinMatch()
{
	table st = PartyUp_GetStatus()
	if ( !st.inParty )
	{
		PU_LocalNotice( Localize( "#PU_UI_YOURE_NOT_IN_A_PARTY" ) )
		return
	}
	if ( !st.leader )
	{
		if ( !PartyUp_CanRejoinLeader( st ) )
		{
			PU_LocalNotice( PartyUp_InTheirMatch() ? Localize( "#PU_UI_YOURE_ALREADY_IN_THE_LEADERS" ) : Localize( "#PU_UI_THE_LEADER_ISNT_IN_A" ) )
			return
		}
		SetConVarBool( "party_follow", true )
		PartyUp_FollowAgain()
		PU_LocalNotice( Localize( "#PU_UI_REJOINING_THE_LEADERS_MATCH" ) )
		return
	}
	if ( PartyUp_LeaderRejoinLabel( st ) == "" )
	{
		PU_LocalNotice( PartyUp_InRemoteGame() ? Localize( "#PU_UI_YOURE_ALREADY_IN_A_MATCH" ) : Localize( "#PU_UI_NO_RECENT_MATCH_TO_REJOIN" ) )
		return
	}
	if ( file.lastMatchHosted )
	{
		// Your own private match closed when you left it, so host a new one and the party
		// follows. Who was in it comes straight back; newcomers have to ready up first.
		PartyUp_ButtonCommand( "host rejoin" )
		return
	}
	// The match the party was already in: only newcomers have to ready up.
	array<string> waiting = PartyUp_RejoinNotReady()
	if ( waiting.len() > 0 )
	{
		PartyUp_ShowNotReadyList( waiting, true )
		return
	}
	PartyUp_JoinServer( file.lastMatch, file.lastMatchId, true )
}

// ---------------------------------------------------------------- the server list

// Asks for the list before a loading screen, so it's there when the loading is done.
void function PartyUp_PrefetchServers()
{
	if ( !NSIsRequestingServerList() )
		NSRequestServerList()
	file.prefetched = true
	file.prefetchedAt = Time()
}

// Gets a fresh server list. False if Northstar's list couldn't be reached.
bool function PartyUp_RequestServers()
{
	bool ready = file.prefetched && fabs( Time() - file.prefetchedAt ) < 45.0
	file.prefetched = false
	if ( !ready && !NSIsRequestingServerList() )
		NSRequestServerList()
	float timeout = Time() + 15.0
	while ( NSIsRequestingServerList() && Time() < timeout )
		WaitFrame()
	return NSMasterServerConnectionSuccessful()
}

// A server by its exact ID, or by name when the ID isn't known or is gone.
ServerInfo ornull function PartyUp_ServerInList( string name, string id )
{
	ServerInfo ornull byName = null
	foreach ( ServerInfo server in NSGetGameServers() )
	{
		if ( id != "" && server.id == id )
			return server
		if ( byName == null && PartyUp_SameServer( server.name, name ) )
			byName = server
	}
	return byName
}

// Joins a server ourselves (as leader the party follows, once we're in).
void function PartyUp_JoinServer( string name, string id, bool rejoining = false )
{
	PartyUp_JoinServerWith( name, id, "", null, PartyUp_JoinEnded, rejoining )
}

// The same for whoever wants to know how it went. `stopped` is asked before connecting. `ended`
// gets the server's name, "" or the problem, and whether the game already showed it. It isn't
// called after a stop. False if a join is going on already.
bool function PartyUp_JoinServerWith( string name, string id, string password, bool functionref() stopped, void functionref( string, string, bool ) ended, bool rejoining = false )
{
	if ( file.joining != "" )
		return false
	thread PartyUp_JoinServerThread( name, id, password, stopped, ended, rejoining )
	return true
}

// Looking for a server or getting its mods can take a while. Is the party still ready to go? ""
// or what changed. Only asked before connecting: once the leader is on their way, everyone's
// ready is used up.
string function PartyUp_CantGo( bool rejoining )
{
	if ( PartyUp_IsFollower() )
		return Localize( "#PU_YOUR_PARTY_LEADER_PICKS_THE" )
	array<string> waiting = rejoining ? PartyUp_RejoinNotReady() : file.notReady
	if ( waiting.len() == 0 )
		return ""
	return Localize( "#PU_UI_YOU_CAN_START_AS_SOON_AS_EVERYONE_IN_THE", PartyUp_NotReadyText( waiting ) )
}

void function PartyUp_JoinServerThread( string name, string id, string password, bool functionref() stopped, void functionref( string, string, bool ) ended, bool rejoining )
{
	string shown = PartyUp_ShownServer( name )
	file.joining = name
	file.joinStatus = Localize( "#PU_UI_JOINING", shown )
	OnThreadEnd( function() : ()
	{
		file.joining = ""
		file.joinStatus = ""
	} )

	string problem = ""
	bool told = false
	ServerInfo ornull found = null
	array<RequiredModInfo> fresh
	for ( ;; )
	{
		if ( !PartyUp_RequestServers() )
		{
			problem = Localize( "#PU_THE_NORTHSTAR_SERVER_LIST_CANT" )
			break
		}
		found = PartyUp_ServerInList( name, id )
		if ( found == null )
		{
			problem = Localize( "#PU_UI_IT_ISNT_IN_THE_SERVER" )
			break
		}
		ServerInfo listed = expect ServerInfo( found )
		name = listed.name
		if ( listed.playerCount >= listed.maxPlayerCount )
		{
			problem = Localize( "#PU_UI_ITS_FULL" )
			break
		}
		if ( listed.requiresPassword && password == "" )
		{
			problem = Localize( "#PU_UI_IT_HAS_A_PASSWORD_JOIN" )
			break
		}
		array<RequiredModInfo> missing = PartyUp_MissingMods( listed.requiredMods )
		if ( missing.len() == 0 || fresh.len() > 0 || ( stopped != null && stopped() ) )
			break
		file.joinStatus = "" // nobody's joining while the question is open
		if ( !PartyUp_SyncAsk( name, missing ) )
		{
			problem = Localize( "#PU_UI_IT_NEEDS_MODS_YOU_DONT" )
			told = true
			break
		}
		file.joinStatus = Localize( "#PU_UI_GETTING_MODS_FOR", shown )
		problem = PartyUp_SyncGet( missing )
		if ( problem != "" )
		{
			told = problem == SYNC_CANCELLED
			break
		}
		file.joinStatus = Localize( "#PU_UI_JOINING", shown )
		fresh = missing // and look again: getting them took a while
	}
	if ( stopped != null && stopped() )
		return
	if ( problem == "" )
		problem = PartyUp_CantGo( rejoining )
	if ( problem == "" && !PartyUp_CouchLetsGo( "#PU_SPLIT_PUBLIC" ) )
	{
		problem = Localize( "#PU_SPLIT_STAYED" )
		told = true
	}
	if ( problem == "" )
	{
		NSTryAuthWithServer( ( expect ServerInfo( found ) ).index, password )
		while ( NSIsAuthenticatingWithServer() )
			WaitFrame()
		if ( !NSWasAuthSuccessful() )
			problem = NSGetAuthFailReason()
	}
	if ( stopped != null && stopped() )
		return
	if ( problem != "" )
	{
		ended( shown, problem, told )
		return
	}
	CloseAllDialogs()
	PartyUp_LoadoutsLeftRelay()
	PartyUp_GoWithMods( name, ( expect ServerInfo( found ) ).requiredMods, fresh, "", true, PartyUp_ManagerAsk() )
	string err = PartyUp_WaitUntilIn( name )
	ended( shown, err == "timeout" ? Localize( "#PU_UI_THE_CONNECTION_TIMED_OUT" ) : err, true )
}

// Loading mods started the menu scripts over while we were on our way somewhere: this is the rest
// of the way. `ask` is the PartyUp Manager's request, if it was one. `problem`: we never left.
void function PartyUp_Arrive( string serverName, bool relay, string ask, string problem )
{
	string shown = PartyUp_ShownServer( serverName )
	file.joining = serverName
	file.joinStatus = Localize( "#PU_UI_JOINING", shown )
	OnThreadEnd( function() : ()
	{
		file.joining = ""
		file.joinStatus = ""
	} )
	if ( ask != "" )
		PartyUp_ManagerOnTheWay( ask, shown )

	string err = problem
	if ( problem != "" )
		wait 1.0 // the menus are just coming back
	else
		err = relay ? PartyUp_WaitUntilInMatch() : PartyUp_WaitUntilIn( serverName )
	if ( ask != "" )
		PartyUp_ManagerArrived( err == "timeout" ? Localize( "#PU_UI_THE_CONNECTION_TIMED_OUT" ) : err )
	if ( err == "" )
		return
	if ( problem != "" )
	{
		PartyUp_Pause( serverName )
		PartyUp_ShowJoinProblem( shown, problem )
		return
	}
	table st = PartyUp_GetStatus()
	if ( !st.inParty || st.leader || st.server != serverName )
		return // the game shows its own box
	if ( err == "timeout" )
		PartyUp_FollowFailed( serverName, Localize( "#PU_UI_THE_CONNECTION_TIMED_OUT_2" ), 10.0 )
	else
		PartyUp_HandleDrop( serverName, err, relay )
}

void function PartyUp_JoinEnded( string shown, string problem, bool told )
{
	if ( problem != "" && !told )
		PartyUp_ShowJoinProblem( shown, problem )
}

void function PartyUp_ShowJoinProblem( string shown, string problem )
{
	if ( uiGlobal.activeMenu == null || IsDialog( uiGlobal.activeMenu ) )
	{
		PU_LocalNotice( Localize( "#PU_UI_YOU_COULDNT_JOIN", shown, problem ) )
		return
	}
	DialogData dialogData
	dialogData.header = Localize( "#PU_UI_COULDNT_JOIN" )
	dialogData.message = ( shown == PartyUp_ShownServer( PARTY_PRIVATE_MATCH ) ? Localize( "#PU_PRIVATE_MATCH" ) : shown ) + "\n\n" + problem
	AddDialogButton( dialogData, "#OK" )
	OpenDialog( dialogData )
}

// ---------------------------------------------------------------- think loop

void function PartyUp_Think()
{
	for ( ;; )
	{
		wait THINK_INTERVAL

		bool hadNotice = false
		for ( ;; )
		{
			string notice = PU_PollNotice()
			if ( notice == "" )
				break
			printt( "[Party] " + notice )
			PartyUp_HubNotice( notice )
			hadNotice = true
		}

		table st = PartyUp_GetStatus()
		PartyUp_WhereThink( st )
		PartyUp_ReadyThink( st )
		PartyUp_ExtrasThink( st, hadNotice )
		PartyUp_LoadoutsThink( st )
		PartyUp_LobbyThink( st )
		PartyUp_QuickInviteThink( st )
		PartyUp_ManagerThink( st )
		PartyUp_SyncThink( st )
		PartyUp_OptionsThink()
		PartyUp_KeysThink()
		PartyUp_KeyboardThink()
		PartyUp_SharedThink()
		PartyUp_LayoutThink()
		if ( !st.steam )
		{
			// Connecting is normal for the first moments; only report real errors, once.
			string err = expect string( st.error )
			if ( !file.steamErrorShown && !st.connecting )
			{
				printt( "[Party] Steam unavailable: " + err )
				file.steamErrorShown = true
			}
			continue
		}

		PartyUp_VoiceTip( st )
		if ( !st.inParty )
		{
			file.lastPublished = "\x01"
			file.pendingServer = "\x01"
			file.lastLeader = ""
			file.onServer = ""
			PartyUp_ClearPause()
			continue
		}

		if ( st.leader )
		{
			file.lastLeader = expect string( st.leaderName )
			file.onServer = ""
			PartyUp_ClearPause()

			// Share where the leader is so members can follow. Only share a server once it has
			// stayed the same for a moment, so loading screens don't send members back and forth.
			string server = PartyUp_CurrentServer()
			bool own = PartyUp_InOwnMatch()

			// Hosting, but now on a server that isn't our own private match (straight to a public
			// server): stop hosting before sharing it, or members would be sent to a match that's gone.
			bool hosting = st.hostMode != ""
			bool lobby = PartyUp_InPrivateLobby()
			bool ours = own || server == PARTY_PRIVATE_MATCH || ( lobby && !PartyUp_KnowsOwnServer() )
			// Hosting was left on, and we're in a match we never had a private lobby for (straight
			// into a public server from the server browser), or on a different server than the
			// one we hosted: that isn't our private match.
			bool stray = hosting && server != "" && !ours && ( file.hostedName == "" ? !IsLobby() || lobby : server != file.hostedName )
			if ( !hosting )
				file.hostedName = ""
			else if ( server != "" && ours )
				file.hostedName = server
			if ( !stray )
			{
				file.strayAt = -1.0
			}
			else
			{
				// Held for a moment: a map change can look like that for an instant.
				if ( file.strayAt < 0.0 )
					file.strayAt = Time()
				if ( Time() - file.strayAt > STRAY_TIME && IsFullyConnected() )
				{
					file.strayAt = -1.0
					file.hostedName = ""
					PU_Command( "HOSTSTOP", "auto" )
				}
				continue
			}

			if ( server != file.pendingServer )
			{
				file.pendingServer = server
				file.pendingSince = Time()
				continue
			}
			// A public server: give our own sign-in and load a few seconds before sending members,
			// or theirs can be refused ("Authentication failed") while the server lets us in.
			if ( Time() - file.pendingSince < ( server != "" && !hosting ? PUBLISH_SETTLE_PUBLIC : PUBLISH_SETTLE ) )
				continue

			// Remember where we are, for "Rejoin Last Match" after leaving or a crash to the lobby.
			if ( server != "" )
			{
				if ( file.lastMatch != server )
				{
					file.lastMatchId = ""
					if ( !hosting ) // hosting clears it by itself, unless it's the last match again
						file.matchMembers = []
				}
				file.lastMatch = server
				file.lastMatchHosted = hosting
				foreach ( i, m in expect array( st.members ) )
				{
					string name = expect string( m )
					if ( i != PartyUp_LeaderIndex( st ) && !file.matchMembers.contains( name ) )
						file.matchMembers.append( name )
				}
				file.lastMatchSeen = Time()
				if ( file.idServer == server && file.resolvedId != "" )
					file.lastMatchId = file.resolvedId
			}

			// Server passwords aren't shared (private matches don't use one).
			if ( server != file.lastPublished && PU_SetServer( server, "" ) )
				file.lastPublished = server

			// Then share the exact server, so same-named servers can't send members elsewhere.
			if ( server == "" && !file.resolving )
				file.idServer = ""
			// Our own match isn't in the list, but another server can have the same name.
			if ( own || server == PARTY_PRIVATE_MATCH )
				continue
			if ( server != "" && file.idServer != server && !file.resolving )
				thread PartyUp_ResolveServerId( server )
			if ( server != "" && file.idServer == server && file.resolvedId != "" && st.serverId != file.resolvedId )
				PU_Command( "SERVERID", file.resolvedId )
			continue
		}

		file.lastPublished = "\x01"
		file.pendingServer = "\x01"
		PartyUp_MemberThink( st )
	}
}

void function PartyUp_MemberThink( table st )
{
	string current = PartyUp_CurrentServer()
	string target = expect string( st.server )
	if ( target != current && PartyUp_SameServer( target, current ) )
		current = target // the leader's PartyUp is an older one
	if ( target != file.lastTarget )
	{
		file.lastTarget = target
		file.targetSince = Time()
	}
	// Made it in: forget earlier failed tries for this server.
	if ( target != "" && current == target && target in file.failCount )
		delete file.failCount[ target ]
	// When the leader hosts a private match, somebody else's game can only be theirs.
	if ( PartyUp_LeaderHosts( st ) && target != "" && PartyUp_InTheirMatch() )
		current = target
	string leaderName = expect string( st.leaderName )

	// Follow Leader was turned back on: start fresh.
	bool follow = GetConVarBool( "party_follow" )
	if ( follow && !file.followed )
		PartyUp_FollowAgain()
	file.followed = follow

	// A new leader took over (the old one left). Don't chase whatever was posted before;
	// follow the new leader once they move to a new server.
	if ( leaderName != file.lastLeader )
	{
		if ( file.lastLeader != "" )
		{
			file.holding = true
			file.holdUntil = Time() + LEADER_CHANGE_HOLD
			PU_LocalNotice( Localize( "#PU_UI_IS_NOW_THE_PARTY_LEADER", leaderName ) )
		}
		file.lastLeader = leaderName
	}
	if ( file.holding )
	{
		if ( Time() < file.holdUntil )
			return
		file.holding = false
		if ( target != "" && target != current )
			PartyUp_Pause( target )
	}

	// Out of the leader's server. The game's error box says why: a timeout or the like gets
	// retried, a kick or AFK removal doesn't. No error box means the player left: don't pull
	// them straight back.
	if ( file.onServer != "" && current != file.onServer && file.joining == "" && file.onServer == target )
	{
		file.dropTarget = target
		file.dropAt = Time()
	}
	file.onServer = current
	if ( file.dropTarget != "" )
	{
		if ( current == file.dropTarget || target != file.dropTarget )
		{
			file.dropTarget = "" // back in, or the leader moved on
		}
		else
		{
			string err = PartyUp_ErrorDialogText()
			if ( err != "" )
			{
				PartyUp_HandleDrop( file.dropTarget, err, PartyUp_LeaderHosts( st ) )
				file.dropTarget = ""
			}
			else if ( Time() - file.dropAt > DROP_DECIDE_TIME )
			{
				PartyUp_Pause( file.dropTarget )
				file.pauseVoluntary = true
				// Readying up is how you ask back in, so leaving clears it.
				if ( st.meReady )
					PU_Command( "UNREADY", "" )
				PU_LocalNotice( Localize( "#PU_UI_YOU_LEFT_SO_YOU_WONT", PartyUp_ShownServer( file.dropTarget ) ) )
				file.dropTarget = ""
			}
			else
			{
				return // still deciding: don't follow yet
			}
		}
	}

	// Readying up means "I want in": a pause from leaving on purpose ends.
	if ( file.hasPause && file.pauseVoluntary && st.meReady )
		PartyUp_ClearPause()

	// The leader moved somewhere new: following resumes. Leaving on purpose lasts through the
	// leader going back to the lobby and re-hosting, but not a move to a different server.
	if ( file.hasPause && target != file.pausedFor && !( file.pauseVoluntary && target == "" ) )
		PartyUp_ClearPause()

	if ( target == "" || target == current || !follow || file.joining != "" )
		return
	if ( file.hasPause && target == file.pausedFor )
		return
	if ( target == file.failedServer && Time() < file.retryAfter )
		return

	// Away from the keyboard: don't load someone into a match they won't play. They join when
	// they're back.
	if ( st.meAfk )
	{
		if ( file.afkTold != target )
			PU_LocalNotice( Localize( "#PU_UI_THE_LEADER_MOVED_TO_WHILE", PartyUp_ShownServer( target ) ) )
		file.afkTold = target
		return
	}
	file.afkTold = ""

	thread PartyUp_FollowTo( target, expect string( st.pass ), expect string( st.serverId ) )
}

// Forgets pauses and failed tries, so we follow the leader from here.
void function PartyUp_FollowAgain()
{
	PartyUp_ClearPause()
	file.failCount = {}
	file.retryAfter = 0.0
	file.dropTarget = ""
}

// Leader: find the exact server we're on in the Northstar server list. Narrow same-named
// servers down by map and mode; give up (members fall back to the name) if still ambiguous.
void function PartyUp_ResolveServerId( string serverName )
{
	file.resolving = true
	OnThreadEnd( function() : ( serverName )
	{
		file.resolving = false
		file.idServer = serverName
	} )
	file.resolvedId = ""

	if ( !PartyUp_RequestServers() || PartyUp_CurrentServer() != serverName )
		return

	array<ServerInfo> matches
	foreach ( ServerInfo server in NSGetGameServers() )
	{
		if ( PartyUp_SameServer( server.name, serverName ) )
			matches.append( server )
	}
	if ( matches.len() > 1 )
	{
		string level = GetActiveLevel()
		string playlist = GetCurrentPlaylistName()
		array<ServerInfo> narrowed
		foreach ( ServerInfo server in matches )
		{
			if ( server.map == level && server.playlist == playlist )
				narrowed.append( server )
		}
		matches = narrowed
	}
	if ( matches.len() == 1 )
		file.resolvedId = matches[0].id
}

void function PartyUp_Pause( string server )
{
	file.hasPause = true
	file.pausedFor = server
	file.pauseVoluntary = false
}

void function PartyUp_ClearPause()
{
	file.hasPause = false
	file.pausedFor = ""
	file.pauseVoluntary = false
}

// ---------------------------------------------------------------- follow the leader

void function PartyUp_FollowTo( string serverName, string password, string serverId )
{
	string shown = PartyUp_ShownServer( serverName )
	file.joining = serverName
	file.joinStatus = Localize( "#PU_UI_JOINING", shown )
	OnThreadEnd( function() : ()
	{
		file.joining = ""
		file.joinStatus = ""
		if ( file.waitingForSlot )
			PU_Command( "WAIT", "0" )
		file.waitingForSlot = false
	} )

	// Picking Sync and Join is an answer already.
	if ( PartyUp_InMatch() && !PartyUp_SyncChosen( serverName ) )
	{
		int delay = minint( maxint( GetConVarInt( "party_follow_delay" ), 0 ), 30 )
		if ( delay > 0 )
		{
			// The game's own on-screen announcement, plus a chat line that says how to stay.
			RunClientScript( "PartyUp_Announce", Localize( "#PU_UI_FOLLOWING_YOUR_PARTY_LEADER" ), Localize( "#PU_UI_JOINING_IN_SECONDS", shown, delay ) )
			PU_LocalNotice( PartyUp_Hint( Localize( "#PU_UI_FOLLOWING_THE_PARTY_LEADER_TO", shown, delay ),
				Localize( "#PU_UI_FOLLOWING_THE_PARTY_LEADER_TO_IN_SECONDS", shown, delay ) ) )
			wait float( delay )
		}

		// Leader may have moved again, or the player opted out.
		if ( !PartyUp_StillFollowing( serverName ) )
			return
	}

	// A private match the leader hosts: connect through our end of the party's connection.
	table relaySt = PartyUp_GetStatus()
	bool hosted = PartyUp_LeaderHosts( relaySt )
	if ( ( !hosted || !relaySt.hostSeats ) && !PartyUp_CouchLetsGo( hosted ? "#PU_SPLIT_OLDER_HOST" : "#PU_SPLIT_PUBLIC" ) )
	{
		PartyUp_Pause( serverName )
		file.pauseVoluntary = true
		return
	}
	if ( hosted )
	{
		// It runs with the leader's mods.
		array<RequiredModInfo> needs = PartyUp_LeaderMods( relaySt )
		array<RequiredModInfo> fresh = PartyUp_MissingMods( needs )
		if ( fresh.len() > 0 && !PartyUp_SyncChosen( serverName ) && PartyUp_SyncSkipped( fresh ) )
		{
			needs = PartyUp_ModsWithout( needs, fresh )
			fresh = []
		}
		if ( fresh.len() > 0 && !PartyUp_FollowSync( serverName, fresh, true ) )
			return

		// A fresh connection each time, so a rejoin after a kick or crash isn't ignored by the game
		// as the old, dropped one. Then wait for the host to answer before connecting: the game
		// gives up after about 10 seconds, and a first connection can take a few.
		PartyUp_LoadoutsRemember() // the last look at them before we're off
		var oldPort = relaySt.tunnelPort
		PU_Command( "RELAYRESET", "" )
		// A host on 1.6.0 or older never answers the check: after a few seconds, connect anyway.
		float relayStart = Time()
		bool relayUp = false
		float answered = -1.0
		while ( Time() < relayStart + 12.0 )
		{
			wait 0.25
			relaySt = PartyUp_GetStatus()
			var port = relaySt.tunnelPort
			if ( port == 0 || port == oldPort )
				continue
			if ( relaySt.tunnelUp && answered < 0.0 )
				answered = Time()
			// Our loadouts are a moment behind. A host before 1.8.0 never takes them.
			bool ready = answered >= 0.0 && ( relaySt.code != "" || Time() > answered + LOADOUTS_WAIT )
			if ( ready || Time() > relayStart + 4.0 )
			{
				relayUp = true
				break
			}
		}
		if ( !relayUp )
		{
			printt( "[Party] No answer from the host before connecting: " + relaySt.relayStats )
			PartyUp_FollowFailed( serverName, Localize( "#PU_UI_THE_LEADERS_MATCH_DIDNT_ANSWER" ), HOSTED_RETRY_COOLDOWN )
			return
		}
		PU_LocalNotice( Localize( "#PU_UI_JOINING_YOUR_LOADOUTS_COME_WITH", shown ) )
		PartyUp_LoadoutsRelayJoined( expect string( relaySt.code ) )
		// 127.0.0.2, not 127.0.0.1: the engine treats 127.0.0.1 as its own local server.
		PartyUp_GoWithMods( serverName, needs, fresh, "127.0.0.2:" + relaySt.tunnelPort, false )
		// The game itself gives up after about 10 seconds ("Connection to server timed out").
		float until = Time() + 15.0
		while ( Time() < until )
		{
			wait 1.0
			if ( PartyUp_InTheirMatch() )
				return
			string refused = PartyUp_ErrorDialogText()
			if ( refused != "" )
			{
				PartyUp_HandleDrop( serverName, refused, true )
				return
			}
		}
		printt( "[Party] The host didn't answer: " + PartyUp_GetStatus().relayStats )
		PartyUp_FollowFailed( serverName, Localize( "#PU_UI_THE_LEADERS_MATCH_DIDNT_ANSWER" ), HOSTED_RETRY_COOLDOWN )
		return
	}

	// The leader only just got there: give their own sign-in a moment to finish, or ours can be
	// refused ("Authentication failed") while the server is still letting them in.
	float settle = JOIN_SETTLE - ( Time() - file.targetSince )
	if ( settle > 0.5 )
		wait settle
	if ( !PartyUp_StillFollowing( serverName ) )
		return

	bool listed = PartyUp_RequestServers()
	if ( !PartyUp_StillFollowing( serverName ) )
		return
	if ( !listed )
	{
		PartyUp_FollowFailed( serverName, Localize( "#PU_UI_THE_NORTHSTAR_SERVER_LIST_CANT" ), 10.0 )
		return
	}

	// Prefer the exact server the leader shared; fall back to the server name.
	ServerInfo ornull found = PartyUp_ServerInList( serverName, serverId )
	if ( found != null )
	{
		ServerInfo first = expect ServerInfo( found )
		if ( first.playerCount >= first.maxPlayerCount )
		{
			if ( !GetConVarBool( "party_wait" ) )
			{
				PartyUp_FollowFailed( serverName, Localize( "#PU_UI_ITS_FULL_2" ) )
				return
			}
			found = PartyUp_WaitForSlot( serverName, serverId )
			if ( found == null )
				return
			file.joinStatus = Localize( "#PU_UI_JOINING", shown )
		}
	}
	if ( found == null )
	{
		PartyUp_FollowFailed( serverName, Localize( "#PU_UI_IT_ISNT_IN_THE_SERVER_LIST" ) )
		return
	}
	ServerInfo target = expect ServerInfo( found )
	if ( target.requiresPassword && password == "" )
	{
		PartyUp_FollowFailed( serverName, Localize( "#PU_UI_IT_HAS_A_PASSWORD_PARTYUP" ) )
		return
	}

	array<RequiredModInfo> fresh = PartyUp_MissingMods( target.requiredMods )
	if ( fresh.len() > 0 )
	{
		if ( !PartyUp_FollowSync( serverName, fresh, false ) )
			return
		// That took a while: the list's numbering can be a different one by now.
		found = PartyUp_RequestServers() ? PartyUp_ServerInList( serverName, serverId ) : null
		if ( found == null )
		{
			PartyUp_FollowFailed( serverName, Localize( "#PU_UI_IT_ISNT_IN_THE_SERVER_LIST" ), 10.0 )
			return
		}
		target = expect ServerInfo( found )
	}

	PU_LocalNotice( Localize( "#PU_UI_JOINING", shown ) )
	NSTryAuthWithServer( target.index, password )
	while ( NSIsAuthenticatingWithServer() )
		WaitFrame()

	if ( !NSWasAuthSuccessful() )
	{
		PartyUp_AuthFailed( serverName, NSGetAuthFailReason() )
		return
	}
	if ( !PartyUp_StillFollowing( serverName ) )
		return

	PartyUp_LoadoutsLeftRelay()
	PartyUp_GoWithMods( serverName, target.requiredMods, fresh, "", true )
	string err = PartyUp_WaitUntilIn( serverName )
	if ( err == "timeout" )
		PartyUp_FollowFailed( serverName, Localize( "#PU_UI_THE_CONNECTION_TIMED_OUT_2" ), 10.0 )
	else if ( err != "" )
		PartyUp_HandleDrop( serverName, err, false ) // refused: wait (or stop) before trying again
}

// Following needs mods we don't have. Gets them if Sync and Join was picked, or else offers that and
// waits. False if we can't go on right now.
bool function PartyUp_FollowSync( string serverName, array<RequiredModInfo> missing, bool optional )
{
	if ( !PartyUp_SyncChosen( serverName ) )
	{
		PartyUp_Pause( serverName )
		PartyUp_SyncOffer( serverName, missing, optional )
		return false
	}
	string shown = PartyUp_ShownServer( serverName )
	file.joinStatus = Localize( "#PU_UI_GETTING_MODS_FOR", shown )
	string problem = PartyUp_SyncGet( missing )
	if ( problem != "" )
	{
		PartyUp_Pause( serverName )
		PartyUp_SyncOffer( serverName, missing, optional, true )
		if ( problem != SYNC_CANCELLED )
			PartyUp_ShowJoinProblem( shown, problem )
		return false
	}
	file.joinStatus = Localize( "#PU_UI_JOINING", shown )
	return PartyUp_StillFollowing( serverName )
}

// The leader's server is full: wait for a free slot, after anyone in the party who waited first.
// Returns the server once there's room for us, or null when we stop waiting.
ServerInfo ornull function PartyUp_WaitForSlot( string serverName, string serverId )
{
	string shown = PartyUp_ShownServer( serverName )
	string from = PartyUp_CurrentServer()
	file.waitingForSlot = true // the joining thread clears it, and tells the party
	PU_Command( "WAIT", "1" )
	PU_LocalNotice( Localize( "#PU_UI_IS_FULL_YOULL_JOIN_AS", shown ) )
	file.joinStatus = Localize( "#PU_UI_WAITING_FOR_A_SLOT_ON", shown )

	for ( ;; )
	{
		wait WAIT_CHECK
		if ( !PartyUp_StillFollowing( serverName ) )
			return null
		// Started playing somewhere else meanwhile: leave them to it.
		if ( PartyUp_CurrentServer() != from )
		{
			PartyUp_Pause( serverName )
			return null
		}
		if ( !PartyUp_RequestServers() )
			continue
		ServerInfo ornull found = PartyUp_ServerInList( serverName, serverId )
		if ( found == null )
		{
			PartyUp_FollowFailed( serverName, Localize( "#PU_UI_IT_ISNT_IN_THE_SERVER_LIST_ANY_MORE" ) )
			return null
		}
		ServerInfo server = expect ServerInfo( found )
		if ( server.maxPlayerCount - server.playerCount > PartyUp_GetStatus().waitAhead )
			return server
	}
	unreachable
}

// After handing the connection to the game: stay "joining" through the loading screen until
// we're on the server (or it fails). Ending sooner let the next think start another join, and
// each new sign-in cancels the one the game is still using ("Authentication Failed").
// Returns "" once in, the game's error text if it refused, or "timeout".
string function PartyUp_WaitUntilIn( string serverName )
{
	float until = Time() + 45.0
	string before = PartyUp_CurrentServer()
	float elsewhereAt = -1.0
	while ( Time() < until )
	{
		wait 0.5
		string here = PartyUp_CurrentServer()
		if ( here != "" && PartyUp_SameServer( here, serverName ) )
			return ""
		// In a game that isn't the one we came from: that's it, whatever it calls itself by now.
		bool elsewhere = here != "" && here != before && IsFullyConnected() && !uiGlobal.isLoading
		if ( !elsewhere )
			elsewhereAt = -1.0
		else if ( elsewhereAt < 0.0 )
			elsewhereAt = Time()
		else if ( Time() - elsewhereAt > 3.0 )
			return ""
		string err = PartyUp_ErrorDialogText()
		if ( err != "" )
			return err
	}
	return "timeout"
}

// The same for a private match, which we reach through the party. There it's the only game we can
// be in.
string function PartyUp_WaitUntilInMatch()
{
	float until = Time() + 45.0
	while ( Time() < until )
	{
		wait 0.5
		if ( PartyUp_InTheirMatch() )
			return ""
		string err = PartyUp_ErrorDialogText()
		if ( err != "" )
			return err
	}
	return "timeout"
}

// Still worth joining: in a party, following on, and the leader is still on that server.
bool function PartyUp_StillFollowing( string serverName )
{
	table st = PartyUp_GetStatus()
	if ( !st.inParty || st.leader || !GetConVarBool( "party_follow" ) )
		return false
	string now = expect string( st.server )
	if ( now != serverName )
	{
		PU_LocalNotice( now == ""
			? Localize( "#PU_UI_THE_LEADER_LEFT_BEFORE_YOU", PartyUp_ShownServer( serverName ) )
			: Localize( "#PU_UI_THE_LEADER_MOVED_ON_FROM", PartyUp_ShownServer( serverName ), PartyUp_ShownServer( now ) ) )
		return false
	}
	if ( file.hasPause && file.pausedFor == serverName )
		return false
	return true
}

// Northstar refused our sign-in to the leader's server. Banned or a password: retrying won't
// help. Full: wait longer. Anything else (usually timing): try again after 5, then 10, then 20 s.
void function PartyUp_AuthFailed( string serverName, string reason )
{
	string low = reason.tolower()
	if ( low.find( "ban" ) != null )
	{
		PartyUp_Pause( serverName )
		PU_LocalNotice( Localize( "#PU_UI_CANT_FOLLOW_THE_LEADER_TO", PartyUp_ShownServer( serverName ), reason ) )
		return
	}
	if ( low.find( "password" ) != null )
	{
		PartyUp_Pause( serverName )
		PU_LocalNotice( Localize( "#PU_UI_CANT_FOLLOW_THE_LEADER_TO_IT_NEEDS_A_PAS", PartyUp_ShownServer( serverName ) ) )
		return
	}
	if ( low.find( "full" ) != null )
	{
		PartyUp_FollowFailed( serverName, Localize( "#PU_UI_ITS_FULL_2" ), 30.0 )
		return
	}
	int tries = serverName in file.failCount ? expect int( file.failCount[ serverName ] ) : 0
	float wait_ = tries == 0 ? 5.0 : ( tries == 1 ? 10.0 : 20.0 )
	PartyUp_FollowFailed( serverName, Localize( "#PU_UI_NORTHSTAR_COULDNT_SIGN_YOU_IN", reason ), wait_ )
}

// The error box the game shows after a disconnect ("Connection to server timed out", a kick
// reason...), or "" if none is open.
string function PartyUp_ErrorDialogText()
{
	var menu = uiGlobal.activeMenu
	if ( menu == null || !IsDialog( menu ) || !( menu in uiGlobal.menuData ) )
		return ""
	if ( uiGlobal.menuData[ menu ].dialogData.header != "#ERROR" )
		return ""
	return uiGlobal.menuData[ menu ].dialogData.message
}

// Dropped from the leader's server with an error. Removed on purpose (kick, ban, AFK, server
// closing): stay out. Anything else (timeout, too many commands, out of sync): try again.
void function PartyUp_HandleDrop( string serverName, string err, bool relay )
{
	string low = err.tolower()
	if ( low.find( "shutting down" ) != null )
	{
		PartyUp_Pause( serverName )
		PU_LocalNotice( relay ? Localize( "#PU_UI_THE_PRIVATE_MATCH_CLOSED_YOULL" ) : Localize( "#PU_UI_THE_MATCH_ON_CLOSED_YOULL", PartyUp_ShownServer( serverName ) ) )
		return
	}
	array<string> removed = [ "kick", "ban", "activity", "full" ]
	foreach ( word in removed )
	{
		if ( low.find( word ) != null )
		{
			PartyUp_Pause( serverName )
			PU_LocalNotice( Localize( "#PU_UI_YOU_WERE_REMOVED_FROM_SO", PartyUp_ShownServer( serverName ), strip( err ) ) )
			return
		}
	}
	// The words of the game and of Northstar for somebody whose number is taken.
	if ( relay && ( low.find( "authentication failed" ) != null || low.find( "already on the server" ) != null ) )
	{
		PartyUp_FollowFailed( serverName, Localize( "#PU_UI_SAME_ACCOUNT" ), HOSTED_RETRY_COOLDOWN )
		return
	}
	PartyUp_FollowFailed( serverName, Localize( "#PU_UI_YOU_WERE_DISCONNECTED", strip( err ) ), relay ? HOSTED_RETRY_COOLDOWN : 10.0 )
}

void function PartyUp_FollowFailed( string serverName, string reason, float cooldown = 30.0 )
{
	int tries = 1
	if ( serverName in file.failCount )
		tries = expect int( file.failCount[ serverName ] ) + 1
	file.failCount[ serverName ] <- tries

	file.failedServer = serverName
	file.retryAfter = Time() + cooldown

	if ( tries >= FOLLOW_MAX_TRIES )
	{
		PartyUp_Pause( serverName )
		PU_LocalNotice( Localize( "#PU_UI_STOPPED_TRYING_TO_FOLLOW_THE", PartyUp_ShownServer( serverName ), reason ) )
	}
	else
	{
		PU_LocalNotice( Localize( "#PU_UI_COULDNT_FOLLOW_THE_LEADER_TO", PartyUp_ShownServer( serverName ), reason, int( cooldown ), tries, FOLLOW_MAX_TRIES ) )
	}
}
