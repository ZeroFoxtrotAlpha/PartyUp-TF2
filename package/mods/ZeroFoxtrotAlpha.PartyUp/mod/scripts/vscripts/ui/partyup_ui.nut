untyped
// PartyUp UI: party screen (Networks menu + footer buttons), console command,
// and follow-the-leader. Steam work is done by the PartyUp plugin (PartyUp_* natives).

global function PartyUp_UIInit
global function PartyUp_ConCommand
global function PartyUp_OpenPartyDialog
global function PartyUp_OpenInvite
global function PartyUp_ShowPartyDialog

const float THINK_INTERVAL = 0.5
const float FOLLOW_DELAY_MIDMATCH = 8.0
const float FOLLOW_RETRY_COOLDOWN = 30.0
const int MAX_PARTY = 8

struct
{
	string lastPublished = "\x01"
	string joining = ""
	string failedServer = ""
	float retryAfter = 0.0
	bool steamErrorShown = false
	string chatLabel = ""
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
	// The lobby is the player's own local server, which friends can't join.
	if ( !IsConnected() || IsLobby() )
		return ""
	return GetConVarString( "ns_server_name" )
}

// ---------------------------------------------------------------- think loop

void function PartyUp_Think()
{
	for ( ;; )
	{
		wait THINK_INTERVAL

		for ( ;; )
		{
			string notice = PU_PollNotice()
			if ( notice == "" )
				break
			printt( "[PartyUp] " + notice )
		}

		table st = PartyUp_GetStatus()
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
			continue
		}

		if ( st.leader )
		{
			// Publish where the leader is so members can follow.
			string server = PartyUp_CurrentServer()
			string pass = server == "" ? "" : GetConVarString( "party_share_password" )
			string key = server + "\n" + pass
			if ( key != file.lastPublished && PU_SetServer( server, pass ) )
				file.lastPublished = key
			continue
		}

		file.lastPublished = "\x01"
		string target = expect string( st.server )
		if ( target == "" || !GetConVarBool( "party_follow" ) || file.joining != "" )
			continue
		if ( target == PartyUp_CurrentServer() )
			continue
		if ( target == file.failedServer && Time() < file.retryAfter )
			continue

		thread PartyUp_FollowTo( target, expect string( st.pass ) )
	}
}

// The lobby's NETWORK chat box carries party chat; label it so.
void function PartyUp_UpdateChatLabel( table st )
{
	if ( !IsConnected() || !IsLobby() )
	{
		file.chatLabel = ""
		return
	}

	// Shows after the "NETWORK |" header, where the Titanfall Network name used to be,
	// e.g. "#Party (2/8) UberEepy [Lead], Friend". The old member list beside the chat
	// is filled by the game itself, so the party members are listed here instead.
	string label = "#Party"
	if ( st.steam && st.inParty )
	{
		array members = expect array( st.members )
		string leaderName = "leaderName" in st ? expect string( st.leaderName ) : ""
		label += " (" + members.len() + "/" + MAX_PARTY + ")"
		array<string> names
		foreach ( m in members )
		{
			string name = expect string( m )
			names.append( name == leaderName ? name + " [Lead]" : name )
		}
		if ( names.len() > 0 )
			label += " " + PartyUp_JoinWith( names, ", " )
	}
	else
	{
		label += " - not in a party. Pick Party under Networks to start one."
	}

	if ( label == file.chatLabel )
		return
	file.chatLabel = label
	UICodeCallback_SetChatroomMode( label )
}

// ---------------------------------------------------------------- follow the leader

void function PartyUp_FollowTo( string serverName, string password )
{
	file.joining = serverName
	OnThreadEnd( function() : ()
	{
		file.joining = ""
	} )

	if ( IsConnected() && !IsLobby() )
	{
		PU_LocalNotice( "Following the party leader to " + serverName + " in " + int( FOLLOW_DELAY_MIDMATCH ) + "s. Type /p stay to stop following." )
		wait FOLLOW_DELAY_MIDMATCH

		// Leader may have moved again, or the player opted out.
		table st = PartyUp_GetStatus()
		if ( !st.steam || !st.inParty || st.leader || st.server != serverName || !GetConVarBool( "party_follow" ) )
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

	ServerInfo target
	bool found = false
	foreach ( ServerInfo server in NSGetGameServers() )
	{
		if ( server.name == serverName )
		{
			target = server
			found = true
			break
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
	if ( target.requiresPassword && password == "" )
	{
		PartyUp_FollowFailed( serverName, "it has a password (the leader can share it with: party sharepass <password>)" )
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
	file.failedServer = serverName
	file.retryAfter = Time() + FOLLOW_RETRY_COOLDOWN
	PU_LocalNotice( "Couldn't follow the leader to " + serverName + ": " + reason )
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
	PartyUp_ShowPartyDialog()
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
		string message = "Leader: " + st.leaderName + "\nMembers (" + members.len() + "/" + MAX_PARTY + "):\n"
		foreach ( name in members )
			message += "   " + name + "\n"
		message += "\nLeader is on: " + ( st.server == "" ? "menus / lobby" : st.server )
		if ( !st.leader )
			message += "\nFollow leader: " + ( GetConVarBool( "party_follow" ) ? "ON" : "OFF" )
		message += "\n\nIn game, type /p <message> for party chat."
		dialogData.message = message

		AddDialogButton( dialogData, "Invite Friends", PartyUp_DialogInvite )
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
			printt( "[PartyUp] Follow leader: " + ( GetConVarBool( "party_follow" ) ? "ON" : "OFF" ) )
			break
		case "sharepass":
			SetConVarString( "party_share_password", args.len() > 1 ? args[1] : "" )
			file.lastPublished = "\x01"
			printt( "[PartyUp] " + ( args.len() > 1 ? "Server password will be shared with the party." : "Stopped sharing the server password." ) )
			break
		case "say":
			args.remove( 0 )
			PU_Say( PartyUp_Join( args ) )
			break
		case "menu":
			PartyUp_ShowPartyDialog()
			break
		case "status":
			PartyUp_PrintStatus()
			break
		default:
			printt( "[PartyUp] party create | invite | accept | leave | follow 0/1 | sharepass <pw> | say <msg> | menu | status" )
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
