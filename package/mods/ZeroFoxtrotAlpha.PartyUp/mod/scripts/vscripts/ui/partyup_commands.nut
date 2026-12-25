untyped
// PartyUp commands and settings. The same commands work from the console ("party ready"), a bound
// key, and chat ("/p ready"); the Party page's buttons run them too. Also: keeping the helper's
// settings in step with the saved ones, hosting a private match, sounds and the update check.

global function PartyUp_ConCommand
global function PartyUp_ChatCommand
global function PartyUp_TalkStart
global function PartyUp_TalkStop
global function PartyUp_ExtrasThink
global function PartyUp_UpdateNotice
global function PartyUp_OpenManager
global function PartyUp_HelpLines
global function PartyUp_QuickChat
global function PartyUp_SayQuick
global function PartyUp_OpenPage
global function PartyUp_LeadsPartyNotHosting
global function PartyUp_DiagLines
global function PartyUp_InMatch
global function PartyUp_ParseInt
global function PartyUp_JoinList

const string PARTYUP_VERSION = "1.7.0"
const string RELEASES_URL = "https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases"
const string LATEST_API = "https://api.github.com/repos/ZeroFoxtrotAlpha/PartyUp-TF2/releases/latest"

struct
{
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
	bool hostChecked = false
	string modList = ""
} file

// Eight lines: the quick chat wheel has eight places, and number keys 1 to 8 pick one.
array<string> function PartyUp_QuickChat()
{
	return [ "Ready!", "Need help!", "Titan ready.", "On my way.", "Regroup!", "Nice one!", "One more match?", "GG!" ]
}

// Quick chat, by its place in the list. "Need help!" in a match also shows the party where you are.
void function PartyUp_SayQuick( int pick )
{
	if ( !PU_Say( PartyUp_QuickChat()[ pick ] ) )
	{
		PartyUp_Reply( "You're not in a party." )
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
		"/p <message> party chat | /p q <1-8> quick chat | /p ready | /p unready",
		"/p invite | /p inviterecent (your last party) | /p accept | /p leave | /p rejoin (last party) | /p letin (from Discord)",
		"/p lead <name> | /p kick <name> | /p name <party name> | /p private on|off",
		"/p host (private match) | /p host stop | /p find [map or mode] | /p servers | /p switch (teams)",
		"/p follow | /p stay | /p back (rejoin the match) | /p sync (get its mods and join) | /p delay <0-30>",
		"/p voice (settings) | /p voice off|push|always|mute | /p jam <Spotify link> | /p settings (everything else)",
		"/p mute|unmute <name> | /p block|unblock <name> | /p fav|unfav <name> | /p dnd on|off|favorites | /p diag"
	]
}

// ---------------------------------------------------------------- commands

// Console and bound keys: "party <command>".
void function PartyUp_ConCommand( array<string> args = [] )
{
	string text = PartyUp_JoinList( args, " " )
	if ( text == "" )
		text = "menu"
	file.fromChat = false
	if ( !PartyUp_RunCommand( text ) )
		PartyUp_Reply( "Unknown party command. Type \"party help\"." )
}

// Chat ("/p <command>") and the Party page's buttons.
void function PartyUp_ChatCommand( string text )
{
	file.fromChat = true
	if ( !PartyUp_RunCommand( text ) )
		PartyUp_Reply( "Unknown party command. Type /p help." )
	file.fromChat = false
}

// The push-to-talk key: "+partytalk" while held, "-partytalk" when let go.
void function PartyUp_TalkStart( array<string> args )
{
	PU_Command( "TALK", "1" )
}

void function PartyUp_TalkStop( array<string> args )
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
				PartyUp_Reply( "You're already in a party, or Steam isn't connected." )
			return true

		case "accept":
			if ( !PU_AcceptInvite() )
				PartyUp_Reply( "You don't have a party invite right now." )
			return true

		case "leave":
			PU_Leave()
			return true

		case "say":
			if ( arg != "" && !PU_Say( arg ) )
				PartyUp_Reply( "You're not in a party." )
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
				PartyUp_Reply( "Usage: /p " + cmd + " <name>" )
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
			PartyUp_Reply( "Quick chat: /p q <number>. " + PartyUp_JoinList( list, " | " ) )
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
			PartyUp_Reply( "Following the party leader." )
			return true

		case "stay":
			SetConVarBool( "party_follow", false )
			PartyUp_Reply( "You'll stay where you are when the leader moves. /p follow turns following back on." )
			return true

		case "delay":
		{
			int seconds = PartyUp_ParseInt( arg, -1 )
			if ( seconds < 0 )
			{
				PartyUp_Reply( "Usage: /p delay <0-30> (seconds before you follow the leader out of a match)." )
				return true
			}
			seconds = minint( seconds, 30 )
			SetConVarInt( "party_follow_delay", seconds )
			PartyUp_Reply( "Follow countdown: " + seconds + " seconds." )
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
			PartyUp_Reply( "Voice chat: " + PartyUp_VoiceMode() + "." )
			return true
		}

		case "dnd":
		{
			array<string> modes = [ "Off", "On", "Favorites Only" ]
			int mode = GetConVarInt( "party_dnd" ) == 0 ? 1 : 0
			if ( onOff == "on" || onOff == "1" )
				mode = 1
			else if ( onOff == "off" || onOff == "0" )
				mode = 0
			else if ( onOff != "" )
				mode = 2
			SetConVarInt( "party_dnd", mode )
			PartyUp_Reply( "Do Not Disturb: " + modes[ mode ] + "." )
			return true
		}

		case "open":
			return PartyUp_RunCommand( "private off" )

		case "private":
			PartyUp_Toggle( "party_private", onOff, "Private Party" )
			return true

		case "sounds":
			PartyUp_Toggle( "party_sounds", onOff, "Sounds" )
			return true

		case "compact":
			PartyUp_Toggle( "party_compact", onOff, "Compact Chat" )
			return true

		case "streamer":
			PartyUp_Toggle( "party_streamer", onOff, "Streamer Mode" )
			return true

		case "colorblind":
			PartyUp_Toggle( "party_colorblind", onOff, "Colorblind Colors" )
			return true

		case "afk":
			PartyUp_Toggle( "party_afk", onOff, "AFK Detection" )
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
	PartyUp_Reply( label + ": " + ( on ? "On" : "Off" ) + "." )
}

void function PartyUp_Send( string name, string arg = "" )
{
	if ( !PartyUp_GetStatus().steam )
		PartyUp_Reply( "Steam isn't connected yet." )
	else
		PU_Command( name, arg )
}

// Opens one of the menus. From chat the chat box is still closing, so give it a moment.
void function PartyUp_OpenPage( string name )
{
	thread PartyUp_OpenPageThread( name )
}

void function PartyUp_OpenPageThread( string name )
{
	WaitFrame()
	WaitFrame()
	if ( !( name in uiGlobal.menus ) )
		return
	var menu = GetMenu( name )
	if ( uiGlobal.activeMenu == menu || ( uiGlobal.activeMenu != null && IsDialog( uiGlobal.activeMenu ) ) )
		return
	AdvanceMenu( menu )
}

array<string> function PartyUp_DiagLines()
{
	table st = PartyUp_GetStatus()
	array<string> lines
	lines.append( "PartyUp " + PARTYUP_VERSION + ", helper " + ( st.helperVersion == "" ? "not running" : expect string( st.helperVersion ) ) )
	lines.append( st.steam ? "Steam: connected as " + st.me : "Steam: not connected (" + st.error + ")" )
	if ( st.inParty )
	{
		lines.append( "Party: " + expect array( st.members ).len() + "/8, leader " + st.leaderName + ( st.leader ? " (you)" : "" ) )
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

// The helper carries the members' connections. Here we set up the listen server to match and open the
// private match once the relay is ready.
void function PartyUp_HostThink( table st )
{
	string mode = expect string( st.hostMode )

	// Crash safety: if the game closed while hosting through the relay, put the server
	// settings back the first time we see we're not hosting.
	if ( !file.hostChecked )
	{
		file.hostChecked = true
		if ( mode == "" && GetConVarBool( "party_relay_hosting" ) )
		{
			PU_SetServerConVar( "ns_auth_allow_insecure", "0" )
			PU_SetServerConVar( "ns_report_server_to_masterserver", "1" )
			SetConVarBool( "party_relay_hosting", false )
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
			file.savedServerPassword = PU_GetServerConVar( "ns_server_password" )
			PU_SetServerConVar( "ns_server_password", "" )
			file.savedServerName = PU_GetServerConVar( "ns_server_name" )
			file.savedOnlyHost = PU_GetServerConVar( "ns_private_match_only_host_can_start" )
		}
		else if ( !hosting && wasHosting )
		{
			PU_SetServerConVar( "ns_server_password", file.savedServerPassword )
			PU_SetServerConVar( "ns_private_match_only_host_can_start", file.savedOnlyHost == "1" ? "1" : "0" )
			// On somebody else's server by now: the name is theirs.
			if ( PU_OwnServer() && file.savedServerName != "" )
				PU_SetServerConVar( "ns_server_name", file.savedServerName )
		}

		if ( mode == "relay" )
		{
			// Members connect straight to us through the relay, so skip master-server sign-in
			// and keep the match out of the public server list.
			PU_SetServerConVar( "ns_auth_allow_insecure", "1" )
			PU_SetServerConVar( "ns_report_server_to_masterserver", "0" )
			SetConVarBool( "party_relay_hosting", true )
		}
		else if ( file.lastHostMode == "relay" )
		{
			PU_SetServerConVar( "ns_auth_allow_insecure", "0" )
			PU_SetServerConVar( "ns_report_server_to_masterserver", "1" )
			SetConVarBool( "party_relay_hosting", false )
		}
		file.lastHostMode = mode
	}

	// Hosting ends with our private match. Left it for the main lobby (the match closed), or
	// went to someone else's game without ever starting it: stop, or members would keep being
	// sent through the relay to a match that isn't there.
	// Only once that's held steady for a few seconds, fully loaded in: during a map change
	// (private lobby to match) the game briefly looks like the main lobby.
	if ( mode == "" )
	{
		file.hostedSeen = false
		file.hostLeftSince = 0.0
	}
	else if ( IsConnected() )
	{
		bool privateLobby = IsLobby() && GetMenuVarBool( "isPrivateMatch" )
		bool mainLobby = IsLobby() && !GetMenuVarBool( "isPrivateMatch" )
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
		PartyUp_HostKeep( "ns_server_password", "" )
		PartyUp_HostKeep( "ns_auth_allow_insecure", "1" )
		PartyUp_HostKeep( "ns_report_server_to_masterserver", "0" )
		// Start Match is the leader's to press, for older PartyUps too.
		PartyUp_HostKeep( "ns_private_match_only_host_can_start", "1" )
		// Members see it by this name, not by the last server the leader was on. On somebody else's
		// server the name is theirs.
		if ( PU_OwnServer() )
			PartyUp_HostKeep( "ns_server_name", PARTY_PRIVATE_MATCH )
	}

	if ( !file.hostPending )
		return
	if ( mode == "relay" )
	{
		file.hostPending = false
		if ( IsConnected() && IsLobby() && !GetMenuVarBool( "isPrivateMatch" ) )
		{
			PU_LocalNotice( "Starting your private match. Your party will follow you in." )
			ClientCommand( "StartPrivateMatchSearch" )
		}
		else if ( PartyUp_InOwnMatch() )
		{
			PU_LocalNotice( "Hosting is ready. Your party is on the way." )
		}
		else
		{
			PU_LocalNotice( "Hosting is ready. Open Private Match from the lobby to start." )
		}
	}
	else if ( mode == "" && Time() - file.hostPendingSince > 2.0 )
	{
		file.hostPending = false // the helper said why
	}
}

// ---------------------------------------------------------------- every think tick (called by partyup_ui.nut)

void function PartyUp_ExtrasThink( table st, bool hadNotice )
{
	if ( !file.updateChecked )
		PartyUp_CheckForUpdate( false )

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
		PU_Command( "BLOCKLIST", GetConVarString( "party_blocked" ) )
		PU_Command( "MUTELIST", GetConVarString( "party_muted" ) )
		PU_Command( "FAVLIST", GetConVarString( "party_favorites" ) )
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
		return "In the Main Menu"
	if ( !IsFullyConnected() ) // on the way: still where we were
		return "PLACE" in file.sent ? file.sent[ "PLACE" ] : ""
	if ( IsLobby() )
		return GetMenuVarBool( "isPrivateMatch" ) ? "Private Match Lobby" : ""
	if ( !IsLevelMultiplayer( GetActiveLevel() ) )
		return "Campaign"
	return Localize( GetGameModeDisplayName( GetCurrentPlaylistName() ) ) + " on " + Localize( GetMapDisplayName( GetActiveLevel() ) )
}

// Our callsign as "<banner>.<patch>.<gen>.<level>", so the party sees our card. Only read in our
// own lobby: a private match host's copy of our profile isn't ours.
string function PartyUp_MyCard()
{
	entity player = GetUIPlayer()
	if ( player == null || !IsLobby() || GetMenuVarBool( "isPrivateMatch" ) || !IsPersistenceAvailable() )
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
			PU_LocalNotice( "PartyUp " + latest + " is out (you have " + PARTYUP_VERSION + "). Update with PartyUp Manager." )
		}
		else if ( reportAlways )
		{
			PartyUp_Reply( "You have the latest PartyUp (" + PARTYUP_VERSION + ")." )
		}
	}
	void functionref( HttpRequestFailure ) onFailure = void function( HttpRequestFailure failure ) : ( reportAlways )
	{
		if ( reportAlways )
			PartyUp_Reply( "Couldn't check for updates: " + failure.errorMessage )
	}

	table<string, array<string> > query
	NSHttpGet( LATEST_API, query, onSuccess, onFailure )
}

// The manager says where it is each time it opens.
void function PartyUp_OpenManager()
{
	if ( PU_Command( "MANAGER" ) )
		return
	string text = "PartyUp doesn't know where your PartyUp Manager is. Open it once yourself (0.3.0-testing.4 or newer), and it opens from here after that."
	if ( uiGlobal.activeMenu == null )
	{
		PU_LocalNotice( text )
		return
	}
	DialogData dialogData
	dialogData.header = "PARTYUP MANAGER"
	dialogData.message = text
	AddDialogButton( dialogData, "#OK" )
	OpenDialog( dialogData )
}

string function PartyUp_UpdateNotice()
{
	return file.updateAvailable == "" ? "" : "PartyUp " + file.updateAvailable + " is out. Update with PartyUp Manager."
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
