untyped
// PartyUp UI: party screen (Networks menu + footer buttons), console command,
// and follow-the-leader. Steam work is done by the PartyUp plugin (PartyUp_* natives).

global function PartyUp_UIInit
global function PartyUp_ConCommand
global function PartyUp_OpenPartyDialog
global function PartyUp_OpenInvite
global function PartyUp_ShowPartyDialog
global function PartyUp_Notice
global function PartyUp_CanRejoinLeader
global function PartyUp_LeaderRejoinLabel
global function PartyUp_RejoinMatch
global function PartyUp_WaitingForReady
global function PartyUp_ShowNotReady

const float THINK_INTERVAL = 0.5
const float FOLLOW_RETRY_COOLDOWN = 30.0
const int FOLLOW_MAX_TRIES = 3
const float PUBLISH_SETTLE = 2.0      // leader: a server must stay the same this long before it's shared
const float LEADER_CHANGE_HOLD = 3.0  // member: wait this long after a new leader takes over
const int MAX_PARTY = 8
const float LEADER_REJOIN_WINDOW = 900.0  // leader: offer the last match for 15 minutes after leaving it

struct
{
	string lastPublished = "\x01"
	string joining = ""
	string failedServer = ""
	float retryAfter = 0.0
	bool steamErrorShown = false
	string chatLabel = ""
	float chatLabelAt = -99.0

	// leader: debounce loading screens
	string pendingServer = "\x01"
	float pendingSince = 0.0
	// leader: the exact server (ID from the server list) for the current server name
	string idServer = ""
	string resolvedId = ""
	bool resolving = false

	// member: don't pull people back to a server they left, or chase a stale one
	string onServer = ""
	bool hasPause = false
	string pausedFor = ""
	string lastLeader = ""
	bool holding = false
	float holdUntil = 0.0
	table failCount = {}
	int lastReset = 0

	// leader: members who haven't readied up (the lobby locks Server Browser and Private Match)
	array<string> notReady = []

	// leader: the last match we were in, so we can get back to it (and take the party along)
	string lastMatch = ""
	string lastMatchId = ""
	bool lastMatchHosted = false
	float lastMatchSeen = -9999.0
} file

void function PartyUp_UIInit()
{
	// Prompt strings written out by hand: Northstar's PrependControllerPrompts only supports X and Y.
	AddMenuFooterOption( GetMenu( "MainMenu" ), BUTTON_BACK, "%[BACK|]% Party", "Party", PartyUp_OpenPartyDialog )
	AddMenuFooterOption( GetMenu( "InGameMPMenu" ), BUTTON_X, "%[X_BUTTON|]% Party", "Party", PartyUp_OpenPartyDialog )
	thread PartyUp_Think()
}

table function PartyUp_GetStatus()
{
	table st = DecodeJSON( PU_Status() )
	if ( !( "steam" in st ) )
		st.steam <- false
	return st
}

string function PartyUp_CurrentServer()
{
	// The main lobby is the player's own local server, which friends can't join.
	// A private match lobby (ours or someone else's) is a real server.
	if ( !IsConnected() )
		return ""
	if ( IsLobby() && !GetMenuVarBool( "isPrivateMatch" ) )
		return ""
	return GetConVarString( "ns_server_name" )
}

// In someone's game (a private match lobby or a match), not our own main lobby.
bool function PartyUp_InRemoteGame()
{
	return IsConnected() && ( !IsLobby() || GetMenuVarBool( "isPrivateMatch" ) )
}

// ---------------------------------------------------------------- ready up

// Leader: who still needs to ready up. Cached here (every think) so the lobby can check it
// every frame without asking the helper.
void function PartyUp_ReadyThink( table st )
{
	file.notReady = []
	if ( !st.steam || !( "inParty" in st ) || !st.inParty || !st.leader || !( "notReady" in st ) )
		return
	foreach ( n in expect array( st.notReady ) )
		file.notReady.append( expect string( n ) )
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
	bool streamer = GetConVarBool( "party_streamer" )
	array<string> lines = []
	foreach ( i, n in file.notReady )
		lines.append( streamer ? "Party member " + ( i + 1 ) : n )
	DialogData dialogData
	dialogData.header = "NOT EVERYONE IS READY"
	dialogData.message = ( lines.len() == 1 ? lines[ 0 ] + " is not ready." : PartyUp_JoinWith( lines, ", " ) + " are not ready." )
		+ "\n\nEveryone in the party has to ready up (Party page, or /p ready) before you can open the server browser or start a private match."
	AddDialogButton( dialogData, "#OK" )
	OpenDialog( dialogData )
}

// A notice in the party chat and on the Party page (for other PartyUp scripts).
void function PartyUp_Notice( string text )
{
	PU_LocalNotice( text )
}

// Member, the leader is on a server, and we're not on it (nor on our way).
bool function PartyUp_CanRejoinLeader( table st )
{
	if ( !st.steam || !( "inParty" in st ) || !st.inParty || st.leader || file.joining != "" )
		return false
	string target = "server" in st ? expect string( st.server ) : ""
	if ( target == "" )
		return false
	if ( PartyUp_LeaderUsesRelay( st ) )
		return !PartyUp_InRemoteGame()
	return PartyUp_CurrentServer() != target
}

bool function PartyUp_LeaderUsesRelay( table st )
{
	return "hostKind" in st && st.hostKind == "relay"
}

// Leader, back in our own lobby, recently in a match: the Party page's rejoin label, or "".
string function PartyUp_LeaderRejoinLabel( table st )
{
	if ( !st.steam || !( "inParty" in st ) || !st.inParty || !st.leader || file.joining != "" )
		return ""
	if ( file.lastMatch == "" || Time() - file.lastMatchSeen > LEADER_REJOIN_WINDOW )
		return ""
	if ( PartyUp_InRemoteGame() || ( "hostMode" in st && st.hostMode != "" ) )
		return ""
	if ( file.lastMatchHosted )
		return ">> Rejoin Last Match (host it again) <<"
	bool streamer = "streamer" in st && st.streamer == true
	return ">> Rejoin " + ( streamer ? "Last Match" : file.lastMatch ) + " <<"
}

// The Party page's rejoin button and /p back.
// Member: go to the leader's match. Leader: back to the last match, and the party follows.
void function PartyUp_RejoinMatch()
{
	table st = PartyUp_GetStatus()
	if ( !st.steam || !( "inParty" in st ) || !st.inParty )
	{
		PU_LocalNotice( "You're not in a party. To get back into your last party, use Rejoin Last Party (or /p rejoin)." )
		return
	}
	if ( !st.leader )
	{
		if ( !PartyUp_CanRejoinLeader( st ) )
		{
			PU_LocalNotice( PartyUp_InRemoteGame() ? "You're already in the leader's match." : "The leader isn't in a match right now, so there's nothing to rejoin yet." )
			return
		}
		array<string> followArgs = [ "follow" ]
		PartyUp_ConCommand( followArgs )
		PU_LocalNotice( "Rejoining the leader's match..." )
		return
	}
	if ( PartyUp_LeaderRejoinLabel( st ) == "" )
	{
		PU_LocalNotice( PartyUp_InRemoteGame() ? "You're already in a match." : "No recent match to rejoin (it's offered for 15 minutes after you leave one)." )
		return
	}
	if ( file.lastMatchHosted )
	{
		// Your own private match closed when you left it, so host a new one and the party
		// follows. Hosting is a new custom match: everyone has to be ready first.
		if ( PartyUp_WaitingForReady() )
		{
			PartyUp_ShowNotReady()
			return
		}
		array<string> hostArgs = [ "host" ]
		PartyUp_ConCommand( hostArgs )
		return
	}
	// Same match the party was already in, so no ready check: members follow as usual.
	thread PartyUp_LeaderRejoinServer( file.lastMatch, file.lastMatchId )
}

void function PartyUp_LeaderRejoinServer( string serverName, string serverId )
{
	file.joining = serverName
	OnThreadEnd( function() : ()
	{
		file.joining = ""
	} )

	PU_LocalNotice( "Rejoining " + serverName + "..." )
	NSRequestServerList()
	float timeout = Time() + 15.0
	while ( NSIsRequestingServerList() && Time() < timeout )
		WaitFrame()
	if ( !NSMasterServerConnectionSuccessful() )
	{
		PU_LocalNotice( "Couldn't rejoin " + serverName + ": couldn't reach the Northstar server list." )
		return
	}

	ServerInfo target
	bool found = false
	foreach ( ServerInfo server in NSGetGameServers() )
	{
		if ( ( serverId != "" && server.id == serverId ) || ( serverId == "" && server.name == serverName ) )
		{
			target = server
			found = true
			break
		}
	}
	if ( !found )
	{
		PU_LocalNotice( "Couldn't rejoin " + serverName + ": it isn't in the server list any more." )
		return
	}
	if ( target.playerCount >= target.maxPlayerCount )
	{
		PU_LocalNotice( "Couldn't rejoin " + serverName + ": it's full." )
		return
	}
	if ( target.requiresPassword )
	{
		PU_LocalNotice( "Couldn't rejoin " + serverName + ": it has a password. Join it from the server browser instead." )
		return
	}

	NSTryAuthWithServer( target.index, "" )
	while ( NSIsAuthenticatingWithServer() )
		WaitFrame()
	if ( !NSWasAuthSuccessful() )
	{
		PU_LocalNotice( "Couldn't rejoin " + serverName + ": " + NSGetAuthFailReason() )
		return
	}
	NSConnectToAuthedServer()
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
			printt( "[PartyUp] " + notice )
			PartyUp_HubNotice( notice )
			hadNotice = true
		}

		table st = PartyUp_GetStatus()
		PartyUp_ReadyThink( st )
		PartyUp_ExtrasThink( st, hadNotice )
		PartyUp_LoadoutsThink( st )
		PartyUp_UpdateChatLabel( st )
		if ( !st.steam )
		{
			// "Connecting to Steam..." is normal for the first moments; only report real errors, once.
			string err = "error" in st ? expect string( st.error ) : "unknown"
			if ( !file.steamErrorShown && err.find( "Connecting" ) != 0 )
			{
				printt( "[PartyUp] Steam unavailable: " + err )
				file.steamErrorShown = true
			}
			continue
		}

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
			if ( server != file.pendingServer )
			{
				file.pendingServer = server
				file.pendingSince = Time()
				continue
			}
			if ( Time() - file.pendingSince < PUBLISH_SETTLE )
				continue

			// Remember where we are, for "Rejoin Last Match" after leaving or a crash to the lobby.
			if ( server != "" )
			{
				if ( file.lastMatch != server )
					file.lastMatchId = ""
				file.lastMatch = server
				file.lastMatchHosted = "hostMode" in st && st.hostMode != ""
				file.lastMatchSeen = Time()
				if ( file.idServer == server && file.resolvedId != "" )
					file.lastMatchId = file.resolvedId
			}

			// Server passwords aren't shared (relay private matches don't use one).
			string pass = ""
			string key = server + "\n" + pass
			if ( key != file.lastPublished && PU_SetServer( server, pass ) )
			{
				file.lastPublished = key
			}

			// Then share the exact server, so same-named servers can't send members elsewhere.
			if ( server == "" && !file.resolving )
				file.idServer = ""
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
	// Through the Steam relay the only game we can be in is the leader's.
	if ( PartyUp_LeaderUsesRelay( st ) && target != "" && PartyUp_InRemoteGame() )
		current = target
	string leaderName = expect string( st.leaderName )

	// "/p follow" or "party follow 1": forget pauses and failed tries.
	int reset = GetConVarInt( "party_follow_reset" )
	if ( reset != file.lastReset )
	{
		file.lastReset = reset
		PartyUp_ClearPause()
		file.failCount = {}
		file.retryAfter = 0.0
	}

	// A new leader took over (the old one left). Don't chase whatever was posted before;
	// follow the new leader once they move to a new server.
	if ( leaderName != file.lastLeader )
	{
		if ( file.lastLeader != "" )
		{
			file.holding = true
			file.holdUntil = Time() + LEADER_CHANGE_HOLD
			PU_LocalNotice( leaderName + " is now the party leader. You'll follow them when they join a new server." )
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

	// Left the leader's server yourself: don't get pulled straight back.
	if ( file.onServer != "" && current != file.onServer && file.joining == "" && file.onServer == target )
	{
		PartyUp_Pause( target )
		PU_LocalNotice( "You left " + target + ", so you won't be pulled back. You'll follow again when the leader moves, or type /p follow." )
	}
	file.onServer = current

	// The leader moved somewhere new: following resumes.
	if ( file.hasPause && target != file.pausedFor )
		PartyUp_ClearPause()

	if ( target == "" || !GetConVarBool( "party_follow" ) || file.joining != "" )
		return
	if ( target == current )
		return
	if ( file.hasPause && target == file.pausedFor )
		return
	if ( target == file.failedServer && Time() < file.retryAfter )
		return

	thread PartyUp_FollowTo( target, expect string( st.pass ), "serverId" in st ? expect string( st.serverId ) : "" )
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

	NSRequestServerList()
	float timeout = Time() + 15.0
	while ( NSIsRequestingServerList() && Time() < timeout )
		WaitFrame()
	if ( !NSMasterServerConnectionSuccessful() || PartyUp_CurrentServer() != serverName )
		return

	array<ServerInfo> matches
	foreach ( ServerInfo server in NSGetGameServers() )
	{
		if ( server.name == serverName )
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

// Mods the server needs that this player doesn't have enabled (core Northstar mods are ignored).
array<string> function PartyUp_MissingMods( ServerInfo server )
{
	array<string> missing
	foreach ( RequiredModInfo mod in server.requiredMods )
	{
		if ( mod.name.find( "Northstar." ) == 0 )
			continue
		bool have = false
		foreach ( ModInfo info in NSGetModInformation( mod.name ) )
		{
			if ( info.enabled && info.version == mod.version )
				have = true
		}
		if ( !have )
			missing.append( mod.name + " " + mod.version )
	}
	return missing
}

void function PartyUp_Pause( string server )
{
	file.hasPause = true
	file.pausedFor = server
}

void function PartyUp_ClearPause()
{
	file.hasPause = false
	file.pausedFor = ""
}

// The lobby's NETWORK chat box carries party chat; label it so.
void function PartyUp_UpdateChatLabel( table st )
{
	if ( !IsConnected() || !IsLobby() )
	{
		file.chatLabel = ""
		return
	}

	// Replaces the "NETWORK | #name" header of the lobby chat box,
	// e.g. "PARTYUP | #Party (2/8) UberEepy [Lead], Friend". The old member list beside the chat
	// is filled by the game itself, so the party members are listed here instead.
	// In a private match lobby the chat box is the match's own chat, so say so.
	if ( GetMenuVarBool( "isPrivateMatch" ) )
	{
		string pmLabel = "PRIVATE MATCH `2| `1party chat: /p <message>"
		if ( pmLabel == file.chatLabel && Time() - file.chatLabelAt < 3.0 )
			return
		file.chatLabel = pmLabel
		file.chatLabelAt = Time()
		UICodeCallback_SetChatroomMode( pmLabel )
		return
	}

	string label = "PARTYUP `2| `1#Party"
	if ( st.steam && st.inParty )
	{
		array members = expect array( st.members )
		array readyList = "readyList" in st ? expect array( st.readyList ) : []
		string leaderName = "leaderName" in st ? expect string( st.leaderName ) : ""
		string me = "me" in st ? expect string( st.me ) : ""
		bool streamer = GetConVarBool( "party_streamer" )
		if ( "partyName" in st && st.partyName != "" )
			label = "PARTYUP `2| `1#" + st.partyName
		label += " (" + members.len() + "/" + MAX_PARTY + ")"
		int waiting = "notReady" in st ? expect array( st.notReady ).len() : 0
		if ( members.len() > 1 )
			label += waiting == 0 ? " `2ALL READY`1" : " `2" + waiting + " NOT READY`1"
		array<string> names
		int hidden = 0
		foreach ( i, m in members )
		{
			string name = expect string( m )
			bool isReady = i < readyList.len() && readyList[ i ] == true
			if ( streamer && name != me )
			{
				hidden++
				continue
			}
			names.append( name == leaderName ? name + " [Lead]" : name + ( isReady ? " [ready]" : " [not ready]" ) )
		}
		if ( hidden > 0 )
			names.append( "+" + hidden + ( hidden == 1 ? " friend" : " friends" ) )
		if ( names.len() > 0 )
			label += " " + PartyUp_JoinWith( names, ", " )
	}
	else
	{
		label += " - not in a party. Pick Party under PartyUp to start one."
	}

	// Re-send now and then: the private lobby has its own chat box that needs the label too.
	if ( label == file.chatLabel && Time() - file.chatLabelAt < 3.0 )
		return
	file.chatLabel = label
	file.chatLabelAt = Time()
	UICodeCallback_SetChatroomMode( label )
}

// ---------------------------------------------------------------- follow the leader

void function PartyUp_FollowTo( string serverName, string password, string serverId )
{
	file.joining = serverName
	OnThreadEnd( function() : ()
	{
		file.joining = ""
	} )

	if ( IsConnected() && !IsLobby() )
	{
		float delay = GetConVarFloat( "party_follow_delay" )
		delay = delay < 0.0 ? 0.0 : ( delay > 30.0 ? 30.0 : delay )
		if ( delay > 0.0 )
		{
			PU_LocalNotice( "Following the party leader to " + serverName + " in " + int( delay ) + "s. Type /p stay to stop following." )
			wait delay
		}

		// Leader may have moved again, or the player opted out.
		table st = PartyUp_GetStatus()
		if ( !st.steam || !st.inParty || st.leader || st.server != serverName || !GetConVarBool( "party_follow" ) )
			return
	}

	// The leader hosts through the Steam relay: connect through our end of the tunnel.
	table relaySt = PartyUp_GetStatus()
	if ( PartyUp_LeaderUsesRelay( relaySt ) )
	{
		if ( !( "tunnelPort" in relaySt ) || relaySt.tunnelPort == 0 )
		{
			PartyUp_FollowFailed( serverName, "the Steam relay isn't ready yet" )
			return
		}
		PU_LocalNotice( "Joining " + serverName + " through the Steam relay (no port forwarding). Your loadouts come with you." )
		PartyUp_LoadoutsRelayJoined()
		// 127.0.0.2, not 127.0.0.1: the engine treats 127.0.0.1 as its own local server.
		ClientCommand( "connect 127.0.0.2:" + relaySt.tunnelPort )
		float until = Time() + 30.0
		while ( Time() < until )
		{
			wait 1.0
			if ( PartyUp_InRemoteGame() )
				return
		}
		table after = PartyUp_GetStatus()
		string stats = "relayStats" in after ? expect string( after.relayStats ) : ""
		PartyUp_FollowFailed( serverName, "the host didn't answer through the Steam relay" + ( stats != "" ? " [" + stats + "]" : "" ) )
		return
	}

	NSRequestServerList()
	float timeout = Time() + 15.0
	while ( NSIsRequestingServerList() && Time() < timeout )
		WaitFrame()

	if ( !NSMasterServerConnectionSuccessful() )
	{
		PartyUp_FollowFailed( serverName, "couldn't reach the Northstar server list" )
		return
	}

	// Prefer the exact server the leader shared; fall back to the server name.
	ServerInfo target
	bool found = false
	if ( serverId != "" )
	{
		foreach ( ServerInfo server in NSGetGameServers() )
		{
			if ( server.id == serverId )
			{
				target = server
				found = true
				break
			}
		}
	}
	if ( !found )
	{
		foreach ( ServerInfo server in NSGetGameServers() )
		{
			if ( server.name == serverName )
			{
				target = server
				found = true
				break
			}
		}
	}

	if ( !found )
	{
		PartyUp_FollowFailed( serverName, "it isn't in the server list" )
		return
	}
	if ( target.playerCount >= target.maxPlayerCount )
	{
		PartyUp_FollowFailed( serverName, "it's full" )
		return
	}
	array<string> missing = PartyUp_MissingMods( target )
	if ( missing.len() > 0 )
	{
		// Retrying won't help until the mods are installed.
		PartyUp_Pause( serverName )
		PU_LocalNotice( "Can't follow the leader to " + serverName + ": you're missing " + PartyUp_JoinWith( missing, ", " ) + ". Join it once from the server browser to download verified mods, or install them, then type /p follow." )
		return
	}
	if ( target.requiresPassword && password == "" )
	{
		PartyUp_FollowFailed( serverName, "it has a password (PartyUp doesn't share server passwords)" )
		return
	}

	PU_LocalNotice( "Joining " + serverName + "..." )
	NSTryAuthWithServer( target.index, password )
	while ( NSIsAuthenticatingWithServer() )
		WaitFrame()

	if ( !NSWasAuthSuccessful() )
	{
		PartyUp_FollowFailed( serverName, NSGetAuthFailReason() )
		return
	}

	NSConnectToAuthedServer()
}

void function PartyUp_FollowFailed( string serverName, string reason )
{
	int tries = 1
	if ( serverName in file.failCount )
		tries = expect int( file.failCount[ serverName ] ) + 1
	file.failCount[ serverName ] <- tries

	file.failedServer = serverName
	file.retryAfter = Time() + FOLLOW_RETRY_COOLDOWN

	if ( tries >= FOLLOW_MAX_TRIES )
	{
		PartyUp_Pause( serverName )
		PU_LocalNotice( "Stopped trying to follow the leader to " + serverName + " (" + reason + "). You'll follow when they move, or type /p follow to try again." )
	}
	else
	{
		PU_LocalNotice( "Couldn't follow the leader to " + serverName + ": " + reason + ". Trying again in " + int( FOLLOW_RETRY_COOLDOWN ) + "s (" + tries + "/" + FOLLOW_MAX_TRIES + ")." )
	}
}

// ---------------------------------------------------------------- party screen

// Menu/footer handlers must be exactly void functionref( var ): no default arguments.
void function PartyUp_OpenInvite( var button )
{
	table st = PartyUp_GetStatus()
	if ( st.steam )
		PartyUp_OpenInviteMenu()
	else
		PartyUp_ShowPartyDialog()
}

void function PartyUp_OpenPartyDialog( var button )
{
	// The Party page replaces the old Party dialog everywhere.
	PartyUp_OpenHub()
}

void function PartyUp_ShowPartyDialog()
{
	table st = PartyUp_GetStatus()
	DialogData dialogData
	dialogData.header = "PARTY"

	if ( !st.steam )
	{
		dialogData.message = "Steam isn't available, so parties are off.\n\n" + ( "error" in st ? st.error : "" ) + "\n\nLaunch Titanfall 2 from Steam with Steam running."
		AddDialogButton( dialogData, "#OK" )
		OpenDialog( dialogData )
		return
	}

	if ( st.inParty )
	{
		array members = expect array( st.members )
		bool streamer = GetConVarBool( "party_streamer" )
		string message = ""
		if ( "partyName" in st && st.partyName != "" )
			message += "Party: " + st.partyName + "\n"
		message += "Leader: " + ( streamer && !st.leader ? "(hidden)" : expect string( st.leaderName ) ) + "\nMembers (" + members.len() + "/" + MAX_PARTY + "):\n"
		foreach ( m in members )
		{
			string memberName = expect string( m )
			message += "   " + ( streamer && memberName != expect string( st.me ) ? "(hidden)" : memberName ) + "\n"
		}
		message += "\nLeader is on: " + ( st.server == "" ? "menus / lobby" : st.server )
		if ( !st.leader )
			message += "\nFollow leader: " + ( GetConVarBool( "party_follow" ) ? "ON" : "OFF" )
		message += "\nChat with /p <message>. Type /p help for every command."
		string update = PartyUp_UpdateNotice()
		if ( update != "" )
			message += "\n\n" + update
		dialogData.message = message

		AddDialogButton( dialogData, "Invite Friends", PartyUp_DialogInvite )
		if ( !st.leader )
			AddDialogButton( dialogData, "meReady" in st && st.meReady ? "Not Ready" : "I'm Ready", PartyUp_DialogReady )
		if ( !st.leader )
			AddDialogButton( dialogData, GetConVarBool( "party_follow" ) ? "Stop Following Leader" : "Follow Leader", PartyUp_DialogToggleFollow )
		AddDialogButton( dialogData, "Leave Party", PartyUp_DialogLeave )
		AddDialogButton( dialogData, "#CLOSE" )
	}
	else
	{
		string message = "You're not in a party.\n\nCreate one and invite Steam friends. Party members follow the leader to whatever server they join."
		if ( st.invite != "" )
		{
			message = st.invite + " invited you to their party.\n\n" + message
			AddDialogButton( dialogData, "Join " + st.invite + "'s Party", PartyUp_DialogAccept )
		}
		dialogData.message = message
		AddDialogButton( dialogData, "Create Party", PartyUp_DialogCreate )
		AddDialogButton( dialogData, "Invite Friends", PartyUp_DialogInvite )
		AddDialogButton( dialogData, "#CLOSE" )
	}

	OpenDialog( dialogData )
}

void function PartyUp_DialogInvite()
{
	// Let the dialog finish closing before the invite menu opens over it.
	thread PartyUp_OpenInviteMenuAfterDialog()
}

void function PartyUp_OpenInviteMenuAfterDialog()
{
	WaitFrame()
	WaitFrame()
	PartyUp_OpenInviteMenu()
}

void function PartyUp_DialogReady()
{
	table st = PartyUp_GetStatus()
	PU_Command( "meReady" in st && st.meReady ? "UNREADY" : "READY", "" )
}

void function PartyUp_DialogCreate()
{
	if ( !PU_Create() )
		PU_LocalNotice( "Couldn't create a party: already in one, or Steam isn't connected." )
}

void function PartyUp_DialogAccept()
{
	PU_AcceptInvite()
}

void function PartyUp_DialogLeave()
{
	PU_Leave()
}

void function PartyUp_DialogToggleFollow()
{
	SetConVarBool( "party_follow", !GetConVarBool( "party_follow" ) )
	thread PartyUp_ReopenDialog()
}

void function PartyUp_ReopenDialog()
{
	WaitFrame()
	PartyUp_ShowPartyDialog()
}

// ---------------------------------------------------------------- console: party <command>

void function PartyUp_ConCommand( array<string> args = [] )
{
	string cmd = args.len() > 0 ? args[0].tolower() : "status"

	switch ( cmd )
	{
		case "create":
			if ( !PU_Create() )
				printt( "[PartyUp] Already in a party, or Steam isn't available." )
			break
		case "invite":
			PartyUp_OpenInviteMenu()
			break
		case "accept":
			if ( !PU_AcceptInvite() )
				printt( "[PartyUp] No pending invite." )
			break
		case "leave":
			PU_Leave()
			break
		case "follow":
			SetConVarBool( "party_follow", args.len() < 2 || args[1] != "0" )
			SetConVarInt( "party_follow_reset", GetConVarInt( "party_follow_reset" ) + 1 )
			printt( "[PartyUp] Follow leader: " + ( GetConVarBool( "party_follow" ) ? "ON" : "OFF" ) )
			break
		case "say":
			args.remove( 0 )
			PU_Say( PartyUp_Join( args ) )
			break
		case "menu":
			PartyUp_OpenHub()
			break
		case "dialog":
			PartyUp_ShowPartyDialog()
			break
		case "status":
			PartyUp_PrintStatus()
			break
		default:
			if ( !PartyUp_RunCommand( PartyUp_Join( args ) ) )
			{
				printt( "[PartyUp] party create | invite | accept | leave | follow 0/1 | say <msg> | menu | status" )
				foreach ( line in PartyUp_HelpLines() )
					printt( "[PartyUp] " + line )
			}
	}
}

void function PartyUp_PrintStatus()
{
	table st = PartyUp_GetStatus()
	if ( !st.steam )
	{
		printt( "[PartyUp] Steam unavailable: " + ( "error" in st ? st.error : "" ) )
		return
	}
	if ( !st.inParty )
	{
		printt( "[PartyUp] Not in a party." + ( st.invite != "" ? " Pending invite from " + st.invite + " (party accept)." : "" ) )
		return
	}
	printt( "[PartyUp] Leader: " + st.leaderName + ( st.leader ? " (you)" : "" ) + " | server: " + ( st.server == "" ? "none" : st.server ) )
	foreach ( name in st.members )
		printt( "[PartyUp]   " + name )
}

string function PartyUp_Join( array<string> parts )
{
	return PartyUp_JoinWith( parts, " " )
}

string function PartyUp_JoinWith( array<string> parts, string sep )
{
	string out = ""
	foreach ( int i, string p in parts )
		out += ( i > 0 ? sep : "" ) + p
	return out
}

// ---------------------------------------------------------------- plugin bridge
// PARTYUP is defined by Northstar only when PartyUp.dll loaded (mod.json PluginDependencies).
// Without it the scripts still compile and the menus keep working.
string function PU_Status()
{
	#if PARTYUP
		return PartyUp_Status()
	#else
		return "{\"steam\":false,\"error\":\"PartyUp plugin (PartyUp.dll) did not load\"}"
	#endif
}

bool function PU_Create()
{
	#if PARTYUP
		return PartyUp_Create()
	#else
		return false
	#endif
}

bool function PU_InviteFriends()
{
	#if PARTYUP
		return PartyUp_InviteFriends()
	#else
		return false
	#endif
}

void function PU_Leave()
{
	#if PARTYUP
		PartyUp_Leave()
	#else
	#endif
}

bool function PU_AcceptInvite()
{
	#if PARTYUP
		return PartyUp_AcceptInvite()
	#else
		return false
	#endif
}

bool function PU_SetServer( string server, string password )
{
	#if PARTYUP
		return PartyUp_SetServer( server, password )
	#else
		return false
	#endif
}

bool function PU_Command( string name, string arg )
{
	#if PARTYUP
		return PartyUp_Command( name, arg )
	#else
		return false
	#endif
}

bool function PU_Say( string message )
{
	#if PARTYUP
		return PartyUp_Say( message )
	#else
		return false
	#endif
}

string function PU_PollNotice()
{
	#if PARTYUP
		return PartyUp_PollNotice()
	#else
		return ""
	#endif
}

void function PU_LocalNotice( string text )
{
	#if PARTYUP
		PartyUp_LocalNotice( text )
	#else
	#endif
}
