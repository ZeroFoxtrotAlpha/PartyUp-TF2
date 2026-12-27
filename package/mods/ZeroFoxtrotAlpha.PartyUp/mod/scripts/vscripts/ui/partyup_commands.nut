untyped
// PartyUp commands and settings. The same commands work from the console ("party ready"), a bound
// key, and chat ("/p ready"); the Party page's buttons run them too. Also: keeping the helper's
// settings in step with the saved ones, hosting a private match, sounds and the update check.

global function PartyUp_ConCommand
global function PartyUp_ChatCommand
global function PartyUp_ButtonCommand
global function PartyUp_TalkStart
global function PartyUp_TalkStop
global function PartyUp_ExtrasThink
global function PartyUp_UpdateNotice
global function PartyUp_OpenManager
global function PartyUp_HasManager
global function PartyUp_HelpLines
global function PartyUp_QuickChat
global function PartyUp_SayQuick
global function PartyUp_PagesInit
global function PartyUp_OpenPage
global function PartyUp_LeadsPartyNotHosting
global function PartyUp_DiagLines
global function PartyUp_InMatch
global function PartyUp_ParseInt
global function PartyUp_JoinList
global function PartyUp_OnOff

const string PARTYUP_VERSION = "1.8.0"
const string RELEASES_URL = "https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases"
const string LATEST_API = "https://api.github.com/repos/ZeroFoxtrotAlpha/PartyUp-TF2/releases/latest"

struct
{
	string openPage = ""
	array<string> typed // commands that haven't run yet
	array<bool> typedInChat
	bool fromChat = false
	var lastChatCount = null
	float listSyncAt = -1.0
	bool updateChecked = false
	string updateAvailable = ""
	// Which helper we're talking to: it's started again if it stops, and then knows nothing.
	var helperId = 0
	// What the helper was last told, for settings it doesn't report back.
	table<string, string> sent
	// Hosting a private match: waiting for the helper to open the way in for members.
	bool hostPending = false
	float hostPendingSince = 0.0
	string lastHostMode = ""
	// Hosting, and we've been in our own private match since it started.
	bool hostedSeen = false
	// When we first looked like we'd left our private match (0: we haven't).
	float hostLeftSince = 0.0
	string savedServerPassword = ""
	string savedServerName = ""
	string savedOnlyHost = ""
	bool splitHosting = false // for split screen, without the party's own hosting
	bool closed = false // only the party gets into the match
	bool hostChecked = false
	string modList = ""
} file

// Eight lines: the quick chat wheel has eight places, and number keys 1 to 8 pick one.
array<string> function PartyUp_QuickChat()
{
	return [ Localize( "#PU_COMMANDS_READY" ), Localize( "#PU_COMMANDS_NEED_HELP" ), Localize( "#PU_COMMANDS_TITAN_READY" ), Localize( "#PU_COMMANDS_ON_MY_WAY" ), Localize( "#PU_COMMANDS_REGROUP" ), Localize( "#PU_COMMANDS_NICE_ONE" ), Localize( "#PU_COMMANDS_ONE_MORE_MATCH" ), Localize( "#PU_COMMANDS_GG" ) ]
}

// Quick chat, by its place in the list. "Need help!" in a match also shows the party where you are.
void function PartyUp_SayQuick( int pick )
{
	if ( !PU_Say( PartyUp_QuickChat()[ pick ] ) )
	{
		PartyUp_Reply( Localize( "#PU_YOURE_NOT_IN_A_PARTY_2" ) )
		return
	}
	if ( pick == 1 && PartyUp_InMatch() )
		RunClientScript( "PartyUp_MarkMe" )
}

// In a multiplayer match, with the in-game scripts running.
bool function PartyUp_InMatch()
{
	return IsFullyConnected() && !IsLobby() && IsLevelMultiplayer( GetActiveLevel() )
}

array<string> function PartyUp_HelpLines()
{
	return [
		Localize( "#PU_COMMANDS_P_MESSAGE_PARTY_CHAT_P" ),
		Localize( "#PU_COMMANDS_P_INVITE_P_INVITERECENT_YOUR" ),
		Localize( "#PU_COMMANDS_P_LEAD_NAME_P_KICK" ),
		Localize( "#PU_COMMANDS_P_HOST_PRIVATE_MATCH_P" ),
		Localize( "#PU_COMMANDS_P_FOLLOW_P_STAY_P" ),
		Localize( "#PU_COMMANDS_P_VOICE_SETTINGS_P_VOICE" ),
		Localize( "#PU_COMMANDS_P_MUTE_UNMUTE_NAME_P" )
	]
}

// ---------------------------------------------------------------- commands

// Console and bound keys: "party <command>".
void function PartyUp_ConCommand( array<string> args = [] )
{
	string text = PartyUp_JoinList( args, " " )
	PartyUp_Typed( text == "" ? "menu" : text, false )
}

// Chat: "/p <command>".
void function PartyUp_ChatCommand( string text )
{
	PartyUp_Typed( text, true )
}

void function PartyUp_Typed( string text, bool inChat )
{
	file.typed.append( text )
	file.typedInChat.append( inChat )
	Signal( uiGlobal.signalDummy, "PartyUpOpenPage" )
}

// The Party page's buttons, which run the same commands.
void function PartyUp_ButtonCommand( string text )
{
	file.fromChat = true
	if ( !PartyUp_RunCommand( text ) )
		PartyUp_Reply( Localize( "#PU_COMMANDS_UNKNOWN_PARTY_COMMAND_TYPE_P" ) )
	file.fromChat = false
}

// The push-to-talk key: "+partytalk" while held, "-partytalk" when let go. In a match the game adds the
// key's number, from a menu it adds nothing.
void function PartyUp_TalkStart( array<string> args = [] )
{
	PU_Command( "TALK", "1" )
}

void function PartyUp_TalkStop( array<string> args = [] )
{
	PU_Command( "TALK", "0" )
}

void function PartyUp_Reply( string text )
{
	if ( file.fromChat )
		PU_LocalNotice( text )
	else
		printt( "[Party] " + text )
}

// Returns false if there's no such command.
bool function PartyUp_RunCommand( string text )
{
	array<string> words = split( strip( text ), " " )
	if ( words.len() == 0 )
		return false
	string cmd = words[0].tolower()
	words.remove( 0 )
	string arg = PartyUp_JoinList( words, " " )
	string onOff = arg.tolower()

	switch ( cmd )
	{
		case "help":
		case "?":
			foreach ( line in PartyUp_HelpLines() )
				PartyUp_Reply( line )
			return true

		// ---- pages
		case "menu":
			PartyUp_OpenPage( "PartyUpHubMenu" )
			return true

		case "settings":
			PartyUp_OpenPage( "PartyUpSettingsMenu" )
			return true

		case "invite":
			PartyUp_OpenPage( "PartyUpInviteMenu" )
			return true

		case "togglemic":
			PartyUp_ToggleMic()
			return true

		case "wheel":
			PartyUp_OpenWheel( false )
			return true

		case "chat":
			PartyUp_OpenWheel( true )
			return true

		case "keys":
		case "binds":
			PartyUp_OpenPage( "MouseKeyboardBindingsMenu" )
			return true

		// ---- the party
		case "create":
			if ( !PU_Create() )
				PartyUp_Reply( Localize( "#PU_COMMANDS_YOURE_ALREADY_IN_A_PARTY" ) )
			return true

		case "accept":
			if ( !PU_AcceptInvite() )
				PartyUp_Reply( Localize( "#PU_COMMANDS_YOU_DONT_HAVE_A_PARTY" ) )
			return true

		case "leave":
			PU_Leave()
			return true

		case "say":
			if ( arg != "" && !PU_Say( arg ) )
				PartyUp_Reply( Localize( "#PU_YOURE_NOT_IN_A_PARTY_2" ) )
			return true

		case "inviterecent":
		case "invitelast":
			PartyUp_Send( "INVITERECENT" )
			return true

		case "steaminvite":
			PartyUp_Send( "STEAMINVITE" )
			return true

		case "rejoin":
			PartyUp_Send( "REJOIN" )
			return true

		case "letin":
			PartyUp_Send( "LETIN" )
			return true

		case "ready":
		case "r":
			PartyUp_Send( "READY" )
			return true

		case "unready":
		case "notready":
			PartyUp_Send( "UNREADY" )
			return true

		case "toggleready":
			PartyUp_Send( PartyUp_GetStatus().meReady ? "UNREADY" : "READY" )
			return true

		case "name":
			PartyUp_Send( "NAME", arg )
			return true

		case "jam":
			PartyUp_Send( "JAM", arg )
			return true

		case "lead":
		case "leader":
		case "kick":
		case "mute":
		case "unmute":
		case "block":
		case "unblock":
		case "fav":
		case "unfav":
			if ( arg == "" )
				PartyUp_Reply( Localize( "#PU_COMMANDS_USAGE_P_NAME", cmd ) )
			else
				PartyUp_Send( cmd == "leader" ? "LEAD" : cmd.toupper(), arg )
			return true

		case "q":
		case "quick":
		{
			array<string> quick = PartyUp_QuickChat()
			int pick = PartyUp_ParseInt( arg, 0 )
			if ( pick >= 1 && pick <= quick.len() )
			{
				PartyUp_SayQuick( pick - 1 )
				return true
			}
			array<string> list
			foreach ( i, line in quick )
				list.append( ( i + 1 ) + " " + line )
			PartyUp_Reply( Localize( "#PU_COMMANDS_QUICK_CHAT_P_Q_NUMBER", PartyUp_JoinList( list, " | " ) ) )
			return true
		}

		case "ping":
			if ( PartyUp_InMatch() )
				RunClientScript( "PartyUp_MarkAim" )
			return true

		// ---- matches
		case "host":
			if ( onOff == "stop" || onOff == "off" )
				PartyUp_Send( "HOSTSTOP" )
			else
				PartyUp_Host( onOff == "rejoin" )
			return true

		case "unhost":
			PartyUp_Send( "HOSTSTOP" )
			return true

		case "find":
			PartyUp_FindServer( arg )
			return true

		case "servers":
			PartyUp_OpenServers( arg )
			return true

		case "switch":
			PartyUp_SwitchTeams( null )
			return true

		case "back":
		case "rejoinmatch":
			PartyUp_RejoinMatch()
			return true

		case "sync":
			PartyUp_SyncAndJoin()
			return true

		case "follow":
			if ( onOff == "0" || onOff == "off" )
				return PartyUp_RunCommand( "stay" )
			SetConVarBool( "party_follow", true )
			PartyUp_FollowAgain()
			PartyUp_Reply( Localize( "#PU_COMMANDS_FOLLOWING_THE_PARTY_LEADER" ) )
			return true

		case "stay":
			SetConVarBool( "party_follow", false )
			PartyUp_Reply( Localize( "#PU_COMMANDS_YOULL_STAY_WHERE_YOU_ARE" ) )
			return true

		case "delay":
		{
			int seconds = PartyUp_ParseInt( arg, -1 )
			if ( seconds < 0 )
			{
				PartyUp_Reply( Localize( "#PU_COMMANDS_USAGE_P_DELAY_0_30" ) )
				return true
			}
			seconds = minint( seconds, 30 )
			SetConVarInt( "party_follow_delay", seconds )
			PartyUp_Reply( Localize( "#PU_COMMANDS_FOLLOW_COUNTDOWN_SECONDS", seconds ) )
			return true
		}

		// ---- settings (the Party Settings page has all of them)
		case "voice":
		{
			int mode = -1
			if ( onOff == "off" || onOff == "0" )
				mode = 0
			else if ( onOff == "push" || onOff == "ptt" || onOff == "1" )
				mode = 1
			else if ( onOff == "always" || onOff == "open" || onOff == "2" )
				mode = 2
			else if ( onOff == "mute" || onOff == "muted" || onOff == "3" )
				mode = 3
			else if ( onOff == "on" || onOff == "unmute" )
				mode = GetConVarInt( "party_voice_last" )
			if ( mode == -1 )
			{
				PartyUp_OpenPage( "PartyUpVoiceMenu" )
				return true
			}
			SetConVarInt( "party_voice", mode )
			PartyUp_Reply( Localize( "#PU_VOICE_CHAT", PartyUp_VoiceMode() ) )
			return true
		}

		case "dnd":
		{
			array<string> modes = [ Localize( "#PU_OFF" ), Localize( "#PU_COMMANDS_ON" ), Localize( "#PU_COMMANDS_FAVORITES_ONLY" ) ]
			int mode = GetConVarInt( "party_dnd" ) == 0 ? 1 : 0
			if ( onOff == "on" || onOff == "1" )
				mode = 1
			else if ( onOff == "off" || onOff == "0" )
				mode = 0
			else if ( onOff != "" )
				mode = 2
			SetConVarInt( "party_dnd", mode )
			PartyUp_Reply( Localize( "#PU_COMMANDS_DO_NOT_DISTURB", modes[ mode ] ) )
			return true
		}

		case "open":
			return PartyUp_RunCommand( "private off" )

		case "private":
			PartyUp_Toggle( "party_private", onOff, Localize( "#PU_PRIVATE_PARTY" ) )
			return true

		case "sounds":
			PartyUp_Toggle( "party_sounds", onOff, Localize( "#PU_COMMANDS_SOUNDS" ) )
			return true

		case "compact":
			PartyUp_Toggle( "party_compact", onOff, Localize( "#PU_COMPACT_CHAT" ) )
			return true

		case "streamer":
			PartyUp_Toggle( "party_streamer", onOff, Localize( "#PU_STREAMER_MODE" ) )
			return true

		case "colorblind":
			PartyUp_Toggle( "party_colorblind", onOff, Localize( "#PU_COLORBLIND_COLORS" ) )
			return true

		case "afk":
			PartyUp_Toggle( "party_afk", onOff, Localize( "#PU_AFK_DETECTION" ) )
			return true

		// ---- help and problems
		case "netcheck":
		case "network":
			PartyUp_Send( "NETCHECK" )
			return true

		case "diag":
		case "status":
			foreach ( line in PartyUp_DiagLines() )
			{
				printt( "[Party] " + line )
				if ( file.fromChat )
					PU_LocalNotice( line )
			}
			return true

		case "update":
			PartyUp_CheckForUpdate( true )
			return true

		case "manager":
			PartyUp_OpenManager()
			return true
	}

	return false
}

void function PartyUp_Toggle( string convar, string value, string label )
{
	bool on
	if ( value == "on" || value == "1" || value == "true" )
		on = true
	else if ( value == "off" || value == "0" || value == "false" )
		on = false
	else
		on = !GetConVarBool( convar )
	SetConVarBool( convar, on )
	PartyUp_Reply( label + ": " + PartyUp_OnOff( on ) + "." )
}

string function PartyUp_OnOff( bool on )
{
	return on ? Localize( "#PU_COMMANDS_ON" ) : Localize( "#PU_OFF" )
}

void function PartyUp_Send( string name, string arg = "" )
{
	if ( !PartyUp_GetStatus().steam )
		PartyUp_Reply( Localize( "#PU_STEAM_ISNT_CONNECTED_YET" ) )
	else
		PU_Command( name, arg )
}

void function PartyUp_PagesInit()
{
	RegisterSignal( "PartyUpOpenPage" )
	thread PartyUp_PagesThread()
}

// Opens one of the menus, a moment later.
void function PartyUp_OpenPage( string name )
{
	file.openPage = name
	Signal( uiGlobal.signalDummy, "PartyUpOpenPage" )
}

// Always the same thread, started with the menus. A page or a box can't be opened from inside a console
// command or by what the match's scripts call, like a /p command from chat: the game's menus stop working
// over the keys they listen for. So those commands run here, too.
void function PartyUp_PagesThread()
{
	for ( ;; )
	{
		while ( file.openPage == "" && file.typed.len() == 0 )
			WaitSignal( uiGlobal.signalDummy, "PartyUpOpenPage" )
		if ( file.typed.len() > 0 )
		{
			WaitFrame()
			string text = file.typed[ 0 ]
			file.fromChat = file.typedInChat[ 0 ]
			file.typed.remove( 0 )
			file.typedInChat.remove( 0 )
			if ( !PartyUp_RunCommand( text ) )
				PartyUp_Reply( file.fromChat ? Localize( "#PU_COMMANDS_UNKNOWN_PARTY_COMMAND_TYPE_P" ) : Localize( "#PU_COMMANDS_UNKNOWN_PARTY_COMMAND_TYPE_PARTY" ) )
			file.fromChat = false
			continue
		}
		// From chat the chat box is still closing, so give it a moment.
		WaitFrame()
		WaitFrame()
		string name = file.openPage
		file.openPage = ""
		if ( !( name in uiGlobal.menus ) )
			continue
		var menu = GetMenu( name )
		if ( uiGlobal.activeMenu == menu || ( uiGlobal.activeMenu != null && IsDialog( uiGlobal.activeMenu ) ) )
			continue
		AdvanceMenu( menu )
	}
}

array<string> function PartyUp_DiagLines()
{
	table st = PartyUp_GetStatus()
	array<string> lines
	lines.append( "PartyUp " + PARTYUP_VERSION + ", helper " + ( st.helperVersion == "" ? "not running" : expect string( st.helperVersion ) ) )
	lines.append( st.steam ? "Steam: connected as " + st.me : "Steam: not connected (" + Localize( expect string( st.error ) ) + ")" )
	if ( st.inParty )
	{
		lines.append( "Party: " + st.peopleCount + "/8, " + expect array( st.members ).len() + " on Steam, leader " + st.leaderName + ( st.leader ? " (you)" : "" ) )
		lines.append( "Leader's server: " + ( st.server == "" ? "none (menus or lobby)" : st.server ) + ( st.serverId != "" ? " (exact server shared)" : "" ) )
	}
	else
	{
		lines.append( "Party: none" + ( st.invite != "" ? " (invited by " + st.invite + ")" : "" ) )
	}
	lines.append( "Private: " + st.private + ", Do Not Disturb: " + GetConVarInt( "party_dnd" ) + ", blocked: " + PartyUp_CountIds( expect string( st.blocked ) )
		+ ", muted: " + PartyUp_CountIds( expect string( st.muted ) ) + ", favorites: " + PartyUp_CountIds( expect string( st.favorites ) ) )
	lines.append( "Follow: " + GetConVarBool( "party_follow" ) + ", countdown " + GetConVarInt( "party_follow_delay" ) + "s, wait when full " + GetConVarBool( "party_wait" )
		+ ", on server: " + ( PartyUp_CurrentServer() == "" ? "no" : PartyUp_CurrentServer() ) + ( PartyUp_InOwnMatch() ? " (your own)" : "" )
		+ ( PartyUp_KnowsOwnServer() ? "" : ", own server unknown" ) )
	lines.append( "Hosting: " + ( st.hostMode != "" ) + ", leader hosting: " + ( st.hostKind != "" ) + ", port " + st.tunnelPort + ", connected " + st.tunnelUp )
	if ( st.relayStats != "" )
		lines.append( "Packets: " + st.relayStats )
	lines.append( "Server: insecure auth " + PU_GetServerConVar( "ns_auth_allow_insecure" ) + ", listed " + PU_GetServerConVar( "ns_report_server_to_masterserver" ) )
	lines.append( "Voice: " + PartyUp_VoiceMode() + ( PartyUp_HasTalkKey() ? ", talk key set" : ", no talk key" ) + ", gain " + GetConVarString( "party_voice_gain" )
		+ ", threshold " + GetConVarString( "party_voice_threshold" ) + ", volume " + GetConVarString( "party_voice_volume" )
		+ ", microphone " + ( GetConVarString( "party_voice_input" ) == "" ? "default" : "picked" ) + ", output " + ( GetConVarString( "party_voice_output" ) == "" ? "default" : "picked" )
		+ ( st.voiceError != "" ? " (" + st.voiceError + ")" : "" ) )
	lines.append( "Discord: " + st.discord + ( st.discordAlone ? "" : ", Northstar's status is on too" ) )
	if ( file.updateAvailable != "" )
		lines.append( "Update available: PartyUp " + file.updateAvailable )
	return lines
}

// ---------------------------------------------------------------- hosting a private match

// For the lobby's Private Match button: true if we lead a party and aren't hosting yet.
// Without a party you get Northstar's normal private match.
bool function PartyUp_LeadsPartyNotHosting()
{
	table st = PartyUp_GetStatus()
	return st.inParty == true && st.leader == true && st.hostMode == ""
}

// Starts a private match for the party. Rejoining our last one: whoever was in it needn't ready
// up again.
void function PartyUp_Host( bool rejoining )
{
	if ( rejoining || PartyUp_HostsAgain() )
	{
		array<string> waiting = PartyUp_RejoinNotReady()
		if ( waiting.len() > 0 )
		{
			PartyUp_ShowNotReadyList( waiting, true )
			return
		}
	}
	else
	{
		if ( PartyUp_IsFollower() )
		{
			PartyUp_ShowLeaderOnly()
			return
		}
		if ( PartyUp_WaitingForReady() )
		{
			PartyUp_ShowNotReady()
			return
		}
		PartyUp_ClearMatchMembers()
	}
	file.hostPending = true
	file.hostPendingSince = Time()
	PartyUp_Send( "HOST" )
}

void function PartyUp_HostKeep( string name, string value )
{
	if ( PU_GetServerConVar( name ) != value )
		PU_SetServerConVar( name, value )
}

// Sign-in, the server list and the game's own removing of idle players, the way they were before hosting:
// "1:<insecure>:<listed>:<idle>". Older PartyUps wrote less of it, and then it's Northstar's own.
void function PartyUp_HostRestore()
{
	array<string> was = split( GetConVarString( "party_relay_hosting" ), ":" )
	PU_SetServerConVar( "ns_auth_allow_insecure", was.len() >= 3 && was[ 1 ] == "1" ? "1" : "0" )
	PU_OnlyTheParty( false ) // whoever comes in signs in again
	PU_SetServerConVar( "ns_report_server_to_masterserver", was.len() >= 3 && was[ 2 ] == "0" ? "0" : "1" )
	PU_SetServerConVar( "idleKick_enable", was.len() == 4 && was[ 3 ] == "0" ? "0" : "1" )
	SetConVarString( "party_relay_hosting", "0" )
}

// Your own server settings, for after hosting. The menu scripts can start over while you host (loading
// mods does that), and then what's set is ours, not yours: the plugin still has what it was.
void function PartyUp_HostSaveYours()
{
	array<string> was = split( PU_Kept( "server" ), " " )
	if ( was.len() != 3 )
	{
		was = [ "=" + PartyUp_EscapeValue( PU_GetServerConVar( "ns_server_password" ) ), "=" + PartyUp_EscapeValue( PU_GetServerConVar( "ns_server_name" ) ),
			"=" + PU_GetServerConVar( "ns_private_match_only_host_can_start" ) ]
		PU_Keep( "server", was[ 0 ] + " " + was[ 1 ] + " " + was[ 2 ] )
	}
	file.savedServerPassword = PartyUp_UnescapeValue( was[ 0 ].slice( 1 ) )
	file.savedServerName = PartyUp_UnescapeValue( was[ 1 ].slice( 1 ) )
	file.savedOnlyHost = was[ 2 ].slice( 1 )
}

// The helper carries the members' connections. Here we set up the listen server to match and open the
// private match once the relay is ready.
void function PartyUp_HostThink( table st )
{
	// Split screen needs the same settings, because the others on the couch don't sign in either.
	string party = expect string( st.hostMode )
	file.splitHosting = PartyUp_SplitOn()
	string mode = party == "" && file.splitHosting ? "relay" : party

	// Crash safety: if the game closed while hosting through the relay, put the server
	// settings back the first time we see we're not hosting.
	if ( !file.hostChecked )
	{
		file.hostChecked = true
		if ( mode == "" && GetConVarString( "party_relay_hosting" ) != "0" )
		{
			PartyUp_HostRestore()
			printt( "[Party] Restored server settings left over from relay hosting." )
		}
	}

	if ( mode != file.lastHostMode )
	{
		bool hosting = mode == "relay"
		bool wasHosting = file.lastHostMode == "relay"
		if ( hosting && !wasHosting )
		{
			// No password: only party members get through the relay. Clear any server password
			// of your own for the match, and put it back afterwards.
			// And nobody else gets in any other way, also not from your own network.
			PartyUp_HostSaveYours()
			file.closed = PU_OnlyTheParty( true )
			if ( file.closed )
				PU_SetServerConVar( "ns_server_password", "" )
			else
				PU_LocalNotice( Localize( "#PU_COMMANDS_CANT_CLOSE_THE_MATCH" ) )
		}
		else if ( !hosting && wasHosting )
		{
			PU_SetServerConVar( "ns_server_password", file.savedServerPassword )
			PU_SetServerConVar( "ns_private_match_only_host_can_start", file.savedOnlyHost == "1" ? "1" : "0" )
			// On somebody else's server by now: the name is theirs.
			if ( PU_OwnServer() && file.savedServerName != "" )
				PU_SetServerConVar( "ns_server_name", file.savedServerName )
			PU_Keep( "server", "" )
		}

		if ( mode == "relay" )
		{
			// Members connect straight to us through the relay, so skip master-server sign-in
			// and keep the match out of the public server list. What it was is saved first, and
			// before it's changed: it has to survive a crash. Already saved: we were hosting before the
			// menu scripts started over.
			if ( GetConVarString( "party_relay_hosting" ) == "0" )
			{
				string insecure = PU_GetServerConVar( "ns_auth_allow_insecure" ) == "1" ? "1" : "0"
				string listed = PU_GetServerConVar( "ns_report_server_to_masterserver" ) == "0" ? "0" : "1"
				string idle = PU_GetServerConVar( "idleKick_enable" ) == "0" ? "0" : "1"
				SetConVarString( "party_relay_hosting", "1:" + insecure + ":" + listed + ":" + idle )
			}
			if ( file.closed )
				PU_SetServerConVar( "ns_auth_allow_insecure", "1" )
			PU_SetServerConVar( "ns_report_server_to_masterserver", "0" )
			// Among friends, nobody's thrown out for getting something to drink.
			PU_SetServerConVar( "idleKick_enable", "0" )
		}
		else if ( file.lastHostMode == "relay" )
		{
			PartyUp_HostRestore()
		}
		file.lastHostMode = mode
	}
	PartyUp_SplitLetIn( mode == "relay" && file.closed )

	// Hosting ends with our private match. Left it for the main lobby (the match closed), or
	// went to someone else's game without ever starting it: stop, or members would keep being
	// sent through the relay to a match that isn't there.
	// Only once that's held steady for a few seconds, fully loaded in: during a map change
	// (private lobby to match) the game briefly looks like the main lobby.
	if ( party == "" )
	{
		file.hostedSeen = false
		file.hostLeftSince = 0.0
	}
	else if ( IsConnected() )
	{
		bool privateLobby = PartyUp_InPrivateLobby()
		bool mainLobby = PartyUp_InMainLobby()
		if ( privateLobby )
			file.hostedSeen = true
		if ( PartyUp_InOwnMatch() )
			file.hostedSeen = true
		bool leftNow = IsFullyConnected() && !privateLobby && ( ( mainLobby && file.hostedSeen ) || ( !IsLobby() && !file.hostedSeen ) )
		if ( !leftNow )
		{
			file.hostLeftSince = 0.0
		}
		else if ( file.hostLeftSince == 0.0 )
		{
			file.hostLeftSince = Time()
		}
		else if ( Time() - file.hostLeftSince > 5.0 )
		{
			file.hostedSeen = false
			file.hostLeftSince = 0.0
			file.hostPending = false
			PU_Command( "HOSTSTOP", "auto" )
			return
		}
	}
	else
	{
		file.hostLeftSince = 0.0
	}

	// Starting a private match re-runs autoexec_ns_server.cfg, which can overwrite these, so keep
	// them in place for as long as we host.
	if ( mode == "relay" )
	{
		// Never without a password and sign-in while somebody else could get in.
		if ( file.closed )
		{
			PartyUp_HostKeep( "ns_server_password", "" )
			PartyUp_HostKeep( "ns_auth_allow_insecure", "1" )
		}
		PartyUp_HostKeep( "ns_report_server_to_masterserver", "0" )
		PartyUp_HostKeep( "idleKick_enable", "0" )
		// Start Match is the leader's to press, for older PartyUps too.
		PartyUp_HostKeep( "ns_private_match_only_host_can_start", "1" )
		// Members see it by this name, not by the last server the leader was on. On somebody else's
		// server the name is theirs.
		if ( PU_OwnServer() )
			PartyUp_HostKeep( "ns_server_name", PARTY_PRIVATE_MATCH )
	}

	if ( !file.hostPending )
		return
	if ( party == "relay" )
	{
		file.hostPending = false
		if ( PartyUp_InMainLobby() )
		{
			PU_LocalNotice( Localize( "#PU_COMMANDS_STARTING_YOUR_PRIVATE_MATCH_YOUR" ) )
			ClientCommand( "StartPrivateMatchSearch" )
		}
		else if ( PartyUp_InOwnMatch() )
		{
			PU_LocalNotice( Localize( "#PU_COMMANDS_HOSTING_IS_READY_YOUR_PARTY" ) )
		}
		else
		{
			PU_LocalNotice( Localize( "#PU_COMMANDS_HOSTING_IS_READY_OPEN_PRIVATE" ) )
		}
	}
	else if ( party == "" && Time() - file.hostPendingSince > 2.0 )
	{
		file.hostPending = false // the helper said why
	}
}

// ---------------------------------------------------------------- every think tick (called by partyup_ui.nut)

void function PartyUp_ExtrasThink( table st, bool hadNotice )
{
	if ( !file.updateChecked )
		PartyUp_CheckForUpdate( false )

	// Split screen works without Steam, too.
	bool split = PartyUp_SplitOn() || file.splitHosting
	if ( !st.steam && split )
		PartyUp_HostThink( st )
	if ( !st.steam )
		return
	// A new helper: tell it everything again, the saved lists first, or its empty ones would be
	// saved over them.
	if ( st.helperId != file.helperId )
	{
		file.helperId = st.helperId
		file.sent = {}
		file.listSyncAt = -1.0
		file.lastChatCount = null
	}

	PartyUp_HostThink( st )

	// Keep the helper's settings in step with the saved ones.
	string dnd = string( GetConVarInt( "party_dnd" ) )
	if ( st.dnd != dnd )
		PU_Command( "DND", dnd )
	if ( st.private != GetConVarBool( "party_private" ) )
		PU_Command( "PRIVATE", GetConVarBool( "party_private" ) ? "1" : "0" )
	if ( st.streamer != GetConVarBool( "party_streamer" ) )
		PU_Command( "STREAMER", GetConVarBool( "party_streamer" ) ? "1" : "0" )
	PartyUp_Sync( "MIC", GetConVarString( "party_voice_input" ) )
	PartyUp_Sync( "SPEAKER", GetConVarString( "party_voice_output" ) )
	PartyUp_Sync( "GAIN", string( int( GetConVarFloat( "party_voice_gain" ) * 100.0 + 0.5 ) ) )
	PartyUp_Sync( "THRESHOLD", string( int( GetConVarFloat( "party_voice_threshold" ) ) ) )
	PartyUp_Sync( "VOLUME", string( int( GetConVarFloat( "party_voice_volume" ) * 100.0 + 0.5 ) ) )
	int voice = GetConVarInt( "party_voice" )
	PartyUp_Sync( "VOICE", string( voice ) )
	if ( ( voice == 1 || voice == 2 ) && voice != GetConVarInt( "party_voice_last" ) )
		SetConVarInt( "party_voice_last", voice ) // what unmuting goes back to
	PartyUp_Sync( "AFK", GetConVarBool( "party_afk" ) ? "1" : "0" )
	PartyUp_Sync( "SONG", GetConVarBool( "party_song" ) ? "1" : "0" )
	int discord = GetConVarInt( "party_discord" )
	PartyUp_Sync( "DISCORDONLY", discord == 2 ? "1" : "0" )
	PartyUp_Sync( "DISCORD", discord != 0 ? GetConVarString( "party_discord_app" ) : "" )
	PartyUp_Sync( "PLACE", PartyUp_Place() )
	if ( file.modList == "" ) // it only changes when mods are loaded, and that starts this over
		file.modList = PartyUp_MyModList()
	PartyUp_Sync( "MODLIST", file.modList )
	string card = PartyUp_MyCard()
	if ( card != "" )
		PartyUp_Sync( "CARD", card )

	// Saved lists of Steam IDs: send them once, then save changes made with block, mute and fav.
	if ( file.listSyncAt < 0.0 )
	{
		// Only once it has all of them: what it reports back is what gets saved from then on.
		if ( PU_Command( "BLOCKLIST", GetConVarString( "party_blocked" ) ) && PU_Command( "MUTELIST", GetConVarString( "party_muted" ) )
			&& PU_Command( "FAVLIST", GetConVarString( "party_favorites" ) ) )
			file.listSyncAt = Time()
	}
	else if ( Time() - file.listSyncAt > 3.0 )
	{
		PartyUp_SaveList( "party_blocked", expect string( st.blocked ) )
		PartyUp_SaveList( "party_muted", expect string( st.muted ) )
		PartyUp_SaveList( "party_favorites", expect string( st.favorites ) )
	}

	// Sound cues
	bool sounds = GetConVarBool( "party_sounds" ) && !GetConVarBool( "party_compact" )
	var chatCount = st.chatCount
	if ( file.lastChatCount != null && chatCount != file.lastChatCount && sounds )
		EmitUISound( "Menu.Accept" )
	else if ( hadNotice && sounds )
		EmitUISound( "UI_Networks_Invitation_Accepted" )
	file.lastChatCount = chatCount
}

// Tells the helper about something it doesn't report back, when it changed.
void function PartyUp_Sync( string name, string value )
{
	if ( name in file.sent && file.sent[ name ] == value )
		return
	if ( PU_Command( name, value ) )
		file.sent[ name ] <- value
}

void function PartyUp_SaveList( string convar, string ids )
{
	if ( GetConVarString( convar ) != ids )
		SetConVarString( convar, ids )
}

// What we're doing, for Steam's and Discord's status: "Attrition on Kodai".
string function PartyUp_Place()
{
	if ( !IsConnected() && !uiGlobal.isLoading )
		return Localize( "#PU_COMMANDS_IN_THE_MAIN_MENU" )
	if ( !IsFullyConnected() ) // on the way: still where we were
		return "PLACE" in file.sent ? file.sent[ "PLACE" ] : ""
	if ( IsLobby() )
		return PartyUp_InPrivateLobby() ? Localize( "#PU_COMMANDS_PRIVATE_MATCH_LOBBY" ) : ""
	if ( !IsLevelMultiplayer( GetActiveLevel() ) )
		return Localize( "#PU_COMMANDS_CAMPAIGN" )
	return Localize( "#PU_COMMANDS_ON_2", Localize( GetGameModeDisplayName( GetCurrentPlaylistName() ) ), Localize( GetMapDisplayName( GetActiveLevel() ) ) )
}

// Our callsign as "<banner>.<patch>.<gen>.<level>", so the party sees our card. Only read in our
// own lobby: a private match host's copy of our profile isn't ours.
string function PartyUp_MyCard()
{
	entity player = GetUIPlayer()
	if ( player == null || !PartyUp_InMainLobby() || !IsPersistenceAvailable() )
		return ""
	return PlayerCallingCard_GetActiveIndex( player ) + "." + PlayerCallsignIcon_GetActiveIndex( player ) + "." + GetGen() + "." + GetLevel()
}

// ---------------------------------------------------------------- update notice

void function PartyUp_CheckForUpdate( bool reportAlways )
{
	file.updateChecked = true
	if ( !reportAlways && !GetConVarBool( "party_update_check" ) )
		return

	void functionref( HttpRequestResponse ) onSuccess = void function( HttpRequestResponse response ) : ( reportAlways )
	{
		if ( !NSIsSuccessHttpCode( response.statusCode ) )
			return
		table data = DecodeJSON( response.body )
		if ( !( "tag_name" in data ) )
			return
		string latest = PartyUp_CleanVersion( expect string( data.tag_name ) )
		if ( PartyUp_IsNewer( latest, PARTYUP_VERSION ) )
		{
			file.updateAvailable = latest
			printt( "[Party] PartyUp " + latest + " is out (you have " + PARTYUP_VERSION + "): " + RELEASES_URL )
			PU_LocalNotice( Localize( PU_Command( "MANAGERUPDATES" ) ? "#PU_COMMANDS_PARTYUP_IS_OUT_YOU_HAVE" : "#PU_COMMANDS_PARTYUP_IS_OUT_MOD_MANAGER_YOU", latest, PARTYUP_VERSION ) )
		}
		else if ( reportAlways )
		{
			PartyUp_Reply( Localize( "#PU_COMMANDS_YOU_HAVE_THE_LATEST_PARTYUP", PARTYUP_VERSION ) )
		}
	}
	void functionref( HttpRequestFailure ) onFailure = void function( HttpRequestFailure failure ) : ( reportAlways )
	{
		if ( reportAlways )
			PartyUp_Reply( Localize( "#PU_COMMANDS_COULDNT_CHECK_FOR_UPDATES", failure.errorMessage ) )
	}

	table<string, array<string> > query
	NSHttpGet( LATEST_API, query, onSuccess, onFailure )
}

// PartyUp works without it, so nothing here offers what only the Manager can do when it isn't there.
bool function PartyUp_HasManager()
{
	return PU_Command( "MANAGERHERE" )
}

// The manager says where it is each time it opens.
void function PartyUp_OpenManager()
{
	if ( PU_Command( "MANAGER" ) )
		return
	string text = Localize( "#PU_COMMANDS_PARTYUP_DOESNT_KNOW_WHERE_YOUR" )
	if ( uiGlobal.activeMenu == null )
	{
		PU_LocalNotice( text )
		return
	}
	DialogData dialogData
	dialogData.header = Localize( "#PU_COMMANDS_PARTYUP_MANAGER" )
	dialogData.message = text
	AddDialogButton( dialogData, "#OK" )
	OpenDialog( dialogData )
}

string function PartyUp_UpdateNotice()
{
	if ( file.updateAvailable == "" )
		return ""
	return Localize( PU_Command( "MANAGERUPDATES" ) ? "#PU_COMMANDS_PARTYUP_IS_OUT_UPDATE_WITH" : "#PU_COMMANDS_PARTYUP_IS_OUT_MOD_MANAGER", file.updateAvailable )
}

string function PartyUp_CleanVersion( string version )
{
	string v = strip( version )
	if ( v.len() > 0 && ( v.slice( 0, 1 ) == "v" || v.slice( 0, 1 ) == "V" ) )
		v = v.slice( 1 )
	var dash = v.find( "-" )
	if ( dash != null )
		v = v.slice( 0, expect int( dash ) )
	return v
}

// "1.10.0" vs "1.9.2", compared number by number
bool function PartyUp_IsNewer( string candidate, string current )
{
	array<string> a = split( candidate, "." )
	array<string> b = split( current, "." )
	for ( int i = 0; i < 3; i++ )
	{
		int x = i < a.len() ? PartyUp_ParseInt( a[i], 0 ) : 0
		int y = i < b.len() ? PartyUp_ParseInt( b[i], 0 ) : 0
		if ( x != y )
			return x > y
	}
	return false
}

// ---------------------------------------------------------------- helpers

int function PartyUp_CountIds( string csv )
{
	return strip( csv ) == "" ? 0 : split( csv, "," ).len()
}

// Whole number from text, or `fallback` if it isn't one (tointeger() errors on bad input).
int function PartyUp_ParseInt( string text, int fallback )
{
	string t = strip( text )
	if ( t == "" || t.len() > 6 )
		return fallback
	for ( int i = 0; i < t.len(); i++ )
	{
		var c = t[i]
		if ( c < '0' || c > '9' )
			return fallback
	}
	return t.tointeger()
}

string function PartyUp_JoinList( array<string> parts, string sep )
{
	string out = ""
	foreach ( i, part in parts )
		out += ( i > 0 ? sep : "" ) + part
	return out
}
