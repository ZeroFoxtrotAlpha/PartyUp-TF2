untyped
// PartyUp extra commands and settings (1.2): leader transfer, ready check, kick, party name,
// mute/block, Do Not Disturb, private parties, quick chat, diagnostics,
// update notice, Discord webhook, sound cues, and keeping settings in sync with the helper.
//
// Used by the "party" console command and by "/p ..." in chat (the client script calls
// PartyUp_ChatCommand through RunUIScript).

global function PartyUp_ChatCommand
global function PartyUp_RunCommand
global function PartyUp_ExtrasThink
global function PartyUp_PostWebhook
global function PartyUp_UpdateNotice
global function PartyUp_HelpLines
global function PartyUp_QuickChat
global function PartyUp_LeadsPartyNotHosting
global function PartyUp_DiagLines
global function PartyUp_KeyLines

const string PARTYUP_VERSION = "1.5.0"
const string RELEASES_URL = "https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases"
const string LATEST_API = "https://api.github.com/repos/ZeroFoxtrotAlpha/PartyUp-TF2/releases/latest"
const float WEBHOOK_MIN_GAP = 60.0

struct
{
	bool fromChat = false
	var lastChatCount = null
	float blockSyncAt = -1.0
	bool updateChecked = false
	string updateAvailable = ""
	string lastWebhookServer = ""
	float lastWebhookAt = -999.0
	// Hosting a private match: waiting for the helper's UPnP check / relay to start it.
	bool hostPending = false
	float hostPendingSince = 0.0
	string lastHostMode = ""
	string savedServerPassword = ""
	bool hostChecked = false
} file

array<string> function PartyUp_QuickChat()
{
	return [ "Ready!", "Need help!", "Titan ready.", "On my way.", "Regroup!", "Heading back to the lobby.", "One more match?", "GG!" ]
}

array<string> function PartyUp_HelpLines()
{
	return [
		"/p <message> chat | /p invite | /p accept | /p leave | /p stay | /p follow",
		"/p ready | /p unready | /p readycheck [cancel] | /p q <1-8> quick chat | /p lead <name> | /p kick <name> | /p name <party name>",
		"/p mute|unmute <name> | /p block|unblock <name> | /p fav|unfav <name> | /p dnd on|off|favorites | /p private on|off",
		"/p group save|invite|delete|list <name> | /p rejoin | /p keys (key binding tips)",
		"/p host (private match: tries UPnP, falls back to the Steam relay) | /p host relay | /p host stop | /p netcheck (can I host?)",
		"/p delay <0-30> | /p sounds on|off | /p compact on|off | /p streamer on|off | /p colorblind on|off | /p diag"
	]
}

// ---------------------------------------------------------------- commands

// From the client script: "/p <text>" where the first word is a command.
void function PartyUp_ChatCommand( string text )
{
	file.fromChat = true
	if ( !PartyUp_RunCommand( text ) )
		PartyUp_Reply( "Unknown party command. Type /p help." )
	file.fromChat = false
}

void function PartyUp_Reply( string text )
{
	if ( file.fromChat )
		PUC_LocalNotice( text )
	else
		printt( "[PartyUp] " + text )
}

// Returns false if the command isn't one of these.
bool function PartyUp_RunCommand( string text )
{
	array<string> words = split( strip( text ), " " )
	if ( words.len() == 0 )
		return false
	string cmd = words[0].tolower()
	words.remove( 0 )
	string arg = PartyUp_JoinWords( words )
	string onOff = arg.tolower()

	switch ( cmd )
	{
		case "help":
		case "?":
			foreach ( line in PartyUp_HelpLines() )
				PartyUp_Reply( line )
			return true

		case "lead":
		case "leader":
			if ( arg == "" )
				PartyUp_Reply( "Usage: /p lead <name>" )
			else
				PartyUp_Send( "LEAD", arg )
			return true

		case "readycheck":
		case "rc":
			if ( onOff == "cancel" || onOff == "end" || onOff == "stop" )
				PartyUp_Send( "READYEND", "" )
			else
				PartyUp_Send( "READYCHECK", "" )
			return true

		case "unready":
		case "notready":
			PartyUp_Send( "UNREADY", "" )
			return true

		case "ready":
		case "r":
			PartyUp_Send( "READY", "" )
			return true

		case "kick":
			if ( arg == "" )
				PartyUp_Reply( "Usage: /p kick <name>" )
			else
				PartyUp_Send( "KICK", arg )
			return true

		case "name":
			PartyUp_Send( "NAME", arg )
			return true

		case "mute":
		case "unmute":
		case "block":
		case "unblock":
		case "fav":
		case "unfav":
			if ( arg == "" )
				PartyUp_Reply( "Usage: /p " + cmd + " <name>" )
			else
				PartyUp_Send( cmd.toupper(), arg )
			return true

		case "dnd":
		{
			int mode
			if ( onOff == "on" || onOff == "1" )
				mode = 1
			else if ( onOff == "off" || onOff == "0" )
				mode = 0
			else if ( onOff == "favorites" || onOff == "fav" || onOff == "favs" || onOff == "2" )
				mode = 2
			else
				mode = GetConVarInt( "party_dnd" ) == 0 ? 1 : 0
			SetConVarInt( "party_dnd", mode )
			if ( mode == 1 )
				PartyUp_Reply( "Do Not Disturb: ON (all party invites are ignored)." )
			else if ( mode == 2 )
				PartyUp_Reply( "Do Not Disturb: FAVORITES ONLY (only favorites can invite you). Add favorites with /p fav <name>." )
			else
				PartyUp_Reply( "Do Not Disturb: OFF." )
			return true
		}

		case "private":
			PartyUp_Toggle( "party_private", onOff, "Private party (invite only)" )
			return true

		case "open":
			SetConVarBool( "party_private", false )
			PartyUp_Reply( "Party is open to your Steam friends." )
			return true

		case "sounds":
			PartyUp_Toggle( "party_sounds", onOff, "Party sounds" )
			return true

		case "compact":
			PartyUp_Toggle( "party_compact", onOff, "Compact mode (party notices hidden from chat)" )
			return true

		case "streamer":
			PartyUp_Toggle( "party_streamer", onOff, "Streamer mode (friends' names hidden)" )
			return true

		case "colorblind":
			PartyUp_Toggle( "party_colorblind", onOff, "Colorblind-friendly party colors" )
			return true

		case "delay":
		{
			if ( arg == "" )
			{
				PartyUp_Reply( "Follow warning mid-match: " + GetConVarFloat( "party_follow_delay" ) + "s. Set it with /p delay <0-30>." )
				return true
			}
			int seconds = PartyUp_ParseInt( arg, -1 )
			if ( seconds < 0 )
			{
				PartyUp_Reply( "Usage: /p delay <0-30>" )
				return true
			}
			if ( seconds > 30 )
				seconds = 30
			SetConVarInt( "party_follow_delay", seconds )
			PartyUp_Reply( "Follow warning mid-match set to " + seconds + "s." )
			return true
		}

		case "q":
		case "quick":
		{
			array<string> quick = PartyUp_QuickChat()
			int pick = PartyUp_ParseInt( arg, 0 )
			if ( pick < 1 || pick > quick.len() )
			{
				string list = ""
				foreach ( i, line in quick )
					list += ( i > 0 ? " | " : "" ) + ( i + 1 ) + " " + line
				PartyUp_Reply( "Quick chat: /p q <number>. " + list )
				return true
			}
			if ( !PUC_Say( quick[ pick - 1 ] ) )
				PartyUp_Reply( "You're not in a party." )
			return true
		}

		case "group":
		case "groups":
		{
			array<string> parts = split( arg, " " )
			string action = parts.len() > 0 ? strip( parts[0] ).tolower() : ""
			if ( parts.len() > 0 )
				parts.remove( 0 )
			if ( action == "" )
				action = "list"
			string groupName = PartyUp_JoinWords( parts )
			if ( action == "save" )
				PartyUp_Send( "GROUPSAVE", groupName )
			else if ( action == "invite" )
				PartyUp_Send( "GROUPINVITE", groupName )
			else if ( action == "delete" || action == "remove" )
				PartyUp_Send( "GROUPDELETE", groupName )
			else if ( action == "list" )
				PartyUp_Send( "GROUPLIST", "" )
			else
				PartyUp_Reply( "Usage: /p group save <name> | /p group invite <name> | /p group delete <name> | /p group list" )
			return true
		}

		case "host":
			if ( onOff == "stop" || onOff == "off" )
			{
				PartyUp_Send( "HOSTSTOP", "" )
				return true
			}
			file.hostPending = true
			file.hostPendingSince = Time()
			PartyUp_Send( "HOST", onOff == "relay" || onOff == "upnp" ? onOff : "auto" )
			return true

		case "netcheck":
		case "network":
			PartyUp_Send( "NETCHECK", "" )
			return true

		case "unhost":
			PartyUp_Send( "HOSTSTOP", "" )
			return true

		case "rejoin":
			PartyUp_Send( "REJOIN", "" )
			return true

		case "keys":
		case "binds":
			foreach ( line in PartyUp_KeyLines() )
				PartyUp_Reply( line )
			return true

		case "webhook":
			if ( arg == "" || onOff == "off" )
			{
				SetConVarString( "party_webhook", "" )
				PartyUp_Reply( "Discord webhook off." )
			}
			else
			{
				SetConVarString( "party_webhook", arg )
				PartyUp_Reply( "Discord webhook set. When you lead a party, joining a server posts it there." )
			}
			return true

		case "diag":
		case "status":
			PartyUp_Diagnostics()
			return true

		case "update":
			file.updateChecked = false
			PartyUp_CheckForUpdate( true )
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
	PartyUp_Reply( label + ": " + ( on ? "ON" : "OFF" ) )
}

void function PartyUp_Send( string name, string arg )
{
	table st = PartyUp_StatusTable()
	if ( !st.steam )
	{
		PartyUp_Reply( "Steam isn't connected yet." )
		return
	}
	PUC_Command( name, arg )
}

void function PartyUp_Diagnostics()
{
	foreach ( line in PartyUp_DiagLines() )
	{
		printt( "[PartyUp] " + line )
		if ( file.fromChat )
			PUC_LocalNotice( line )
	}
	if ( file.fromChat )
		PUC_LocalNotice( "The same report is in the console and your Northstar log, for bug reports." )
}

array<string> function PartyUp_KeyLines()
{
	return [
		"Bind party commands to keys in the console (~), for example:",
		"bind F5 \"party readycheck\"   (start a ready check)",
		"bind F6 \"party ready\"   (I'm ready)",
		"bind F7 \"party q 1\"   (quick chat: Ready!)",
		"bind F8 \"party menu\"   (open this page)"
	]
}

array<string> function PartyUp_DiagLines()
{
	table st = PartyUp_StatusTable()
	array<string> lines
	lines.append( "PartyUp scripts " + PARTYUP_VERSION + ( "helperVersion" in st ? ", helper " + st.helperVersion : "" ) )
	if ( !st.steam )
	{
		lines.append( "Steam: not connected (" + ( "error" in st ? st.error : "unknown" ) + ")" )
	}
	else
	{
		lines.append( "Steam: connected as " + st.me )
		if ( st.inParty )
		{
			array members = expect array( st.members )
			lines.append( "Party: " + members.len() + "/8, leader " + st.leaderName + ( st.leader ? " (you)" : "" ) + ( st.partyName != "" ? ", name \"" + st.partyName + "\"" : "" ) )
			lines.append( "Leader's server: " + ( st.server == "" ? "none (menus/lobby)" : st.server ) + ( st.serverId != "" ? " (exact server shared)" : "" ) )
		}
		else
		{
			lines.append( "Party: none" + ( st.invite != "" ? " (invite from " + st.invite + ")" : "" ) )
		}
		string dndText = st.dnd == "1" ? "on" : ( st.dnd == "2" ? "favorites only" : "off" )
		lines.append( "Private: " + st.private + ", Do Not Disturb: " + dndText + ", streamer: " + st.streamer )
		lines.append( "Blocked: " + PartyUp_CountIds( expect string( st.blocked ) ) + ", muted: " + PartyUp_CountIds( expect string( st.muted ) ) + ", favorites: " + PartyUp_CountIds( expect string( st.favorites ) ) )
	}
	lines.append( "Follow: " + GetConVarBool( "party_follow" ) + ", warning " + GetConVarFloat( "party_follow_delay" ) + "s, on server: " + ( IsConnected() && !IsLobby() ? GetConVarString( "ns_server_name" ) : "no" ) )
	lines.append( "Sounds " + GetConVarBool( "party_sounds" ) + ", compact " + GetConVarBool( "party_compact" ) + ", streamer " + GetConVarBool( "party_streamer" ) + ", colorblind " + GetConVarBool( "party_colorblind" ) + ", webhook " + ( GetConVarString( "party_webhook" ) != "" ) )
	if ( st.steam && "hostMode" in st )
	{
		string mode = expect string( st.hostMode )
		string kind = expect string( st.hostKind )
		lines.append( "Hosting: " + ( mode == "" ? "off" : mode ) + ( mode == "upnp" ? " (" + st.hostAddr + ")" : "" ) + ", password " + ( GetConVarString( "party_host_password" ) != "" ? "set by PartyUp" : "none" ) )
		lines.append( "Leader's hosting: " + ( kind == "" ? "none" : kind ) + ", relay port " + st.tunnelPort + ", relay connected " + st.tunnelUp )
		if ( "relayStats" in st && st.relayStats != "" )
			lines.append( "Relay packets: " + st.relayStats )
		lines.append( "Server: insecure auth " + PUC_GetServerConVar( "ns_auth_allow_insecure" ) + ", listed " + PUC_GetServerConVar( "ns_report_server_to_masterserver" ) )
	}
	if ( file.updateAvailable != "" )
		lines.append( "Update available: PartyUp " + file.updateAvailable )

	return lines
}

// ---------------------------------------------------------------- hosting a private match

// For the lobby's Private Match button: true if we lead a party and aren't hosting yet.
// Without a party you get Northstar's normal private match.
bool function PartyUp_LeadsPartyNotHosting()
{
	table st = PartyUp_StatusTable()
	if ( !st.steam || !st.inParty || !st.leader )
		return false
	if ( "hostMode" in st && st.hostMode != "" )
		return false
	return true
}

void function PartyUp_HostKeep( string name, string value )
{
	if ( PUC_GetServerConVar( name ) != value )
		PUC_SetServerConVar( name, value )
}

// The helper does the network part (UPnP self-check, then the Steam relay). Here we set up the
// listen server to match and open the private match once the network side is ready.
void function PartyUp_HostThink( table st )
{
	string mode = "hostMode" in st ? expect string( st.hostMode ) : ""

	// Crash safety: if the game closed while hosting through the relay, put the server
	// settings back the first time we see we're not hosting.
	if ( !file.hostChecked )
	{
		file.hostChecked = true
		if ( mode == "" && GetConVarBool( "party_relay_hosting" ) )
		{
			PUC_SetServerConVar( "ns_auth_allow_insecure", "0" )
			PUC_SetServerConVar( "ns_report_server_to_masterserver", "1" )
			SetConVarBool( "party_relay_hosting", false )
			printt( "[PartyUp] Restored server settings left over from relay hosting." )
		}
	}

	if ( mode != file.lastHostMode )
	{
		bool hosting = mode == "upnp" || mode == "relay"
		bool wasHosting = file.lastHostMode == "upnp" || file.lastHostMode == "relay"
		if ( hosting && !wasHosting )
		{
			// Lock the match with a fresh random password. Party members get it through the
			// Steam party; nobody else can join, even though the match shows in the server list.
			string password = "hostPass" in st ? expect string( st.hostPass ) : ""
			file.savedServerPassword = PUC_GetServerConVar( "ns_server_password" )
			SetConVarString( "party_host_password", password )
			PUC_SetServerConVar( "ns_server_password", password )
		}
		else if ( !hosting && wasHosting )
		{
			SetConVarString( "party_host_password", "" )
			PUC_SetServerConVar( "ns_server_password", file.savedServerPassword )
		}

		if ( mode == "relay" )
		{
			// Members connect straight to us through the relay, so skip master-server sign-in
			// and keep the match out of the public server list.
			PUC_SetServerConVar( "ns_auth_allow_insecure", "1" )
			PUC_SetServerConVar( "ns_report_server_to_masterserver", "0" )
			SetConVarBool( "party_relay_hosting", true )
		}
		else if ( file.lastHostMode == "relay" )
		{
			PUC_SetServerConVar( "ns_auth_allow_insecure", "0" )
			PUC_SetServerConVar( "ns_report_server_to_masterserver", "1" )
			SetConVarBool( "party_relay_hosting", false )
		}
		file.lastHostMode = mode
	}

	// Starting a private match re-runs autoexec_ns_server.cfg, which can overwrite these, so keep
	// them in place for as long as we host.
	if ( mode == "upnp" || mode == "relay" )
	{
		PartyUp_HostKeep( "ns_server_password", "hostPass" in st ? expect string( st.hostPass ) : "" )
		PartyUp_HostKeep( "ns_auth_allow_insecure", mode == "relay" ? "1" : "0" )
		PartyUp_HostKeep( "ns_report_server_to_masterserver", mode == "relay" ? "0" : "1" )
	}

	if ( !file.hostPending )
		return
	if ( mode == "upnp" || mode == "relay" )
	{
		file.hostPending = false
		if ( IsConnected() && IsLobby() && !GetMenuVarBool( "isPrivateMatch" ) )
		{
			PUC_LocalNotice( "Starting your private match. Party members will follow you in." )
			ClientCommand( "StartPrivateMatchSearch" )
		}
		else
		{
			PUC_LocalNotice( "Hosting is ready. Open Private Match from the lobby to start." )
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

	PartyUp_HostThink( st )

	// Keep the helper's settings in step with the saved ones.
	string dnd = GetConVarInt( "party_dnd" ) <= 0 ? "0" : ( GetConVarInt( "party_dnd" ) == 1 ? "1" : "2" )
	if ( st.dnd != dnd )
		PUC_Command( "DND", dnd )
	if ( st.private != GetConVarBool( "party_private" ) )
		PUC_Command( "PRIVATE", GetConVarBool( "party_private" ) ? "1" : "0" )
	if ( st.streamer != GetConVarBool( "party_streamer" ) )
		PUC_Command( "STREAMER", GetConVarBool( "party_streamer" ) ? "1" : "0" )

	// Saved lists of Steam IDs: send them once, then save changes made with /p block, mute and fav.
	if ( file.blockSyncAt < 0.0 )
	{
		PUC_Command( "BLOCKLIST", GetConVarString( "party_blocked" ) )
		PUC_Command( "MUTELIST", GetConVarString( "party_muted" ) )
		PUC_Command( "FAVLIST", GetConVarString( "party_favorites" ) )
		if ( GetConVarBool( "party_autorejoin" ) && !st.inParty )
			PUC_Command( "REJOIN", "" )
		file.blockSyncAt = Time()
	}
	else if ( Time() - file.blockSyncAt > 3.0 )
	{
		if ( st.blocked != GetConVarString( "party_blocked" ) )
			SetConVarString( "party_blocked", expect string( st.blocked ) )
		if ( st.muted != GetConVarString( "party_muted" ) )
			SetConVarString( "party_muted", expect string( st.muted ) )
		if ( st.favorites != GetConVarString( "party_favorites" ) )
			SetConVarString( "party_favorites", expect string( st.favorites ) )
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
			printt( "[PartyUp] PartyUp " + latest + " is out (you have " + PARTYUP_VERSION + "): " + RELEASES_URL )
			PUC_LocalNotice( "PartyUp " + latest + " is out (you have " + PARTYUP_VERSION + "). Get it at " + RELEASES_URL )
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

string function PartyUp_UpdateNotice()
{
	return file.updateAvailable == "" ? "" : "PartyUp " + file.updateAvailable + " is out: " + RELEASES_URL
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

// ---------------------------------------------------------------- Discord webhook

// Called when the party leader's server is shared with the party.
void function PartyUp_PostWebhook( string server, string partyName, string leaderName, int memberCount )
{
	string url = strip( GetConVarString( "party_webhook" ) )
	if ( url == "" || server == "" )
		return
	if ( url.find( "https://discord.com/api/webhooks/" ) != 0 && url.find( "https://discordapp.com/api/webhooks/" ) != 0 )
		return
	if ( server == file.lastWebhookServer && Time() - file.lastWebhookAt < WEBHOOK_MIN_GAP * 10.0 )
		return
	if ( Time() - file.lastWebhookAt < WEBHOOK_MIN_GAP )
		return
	file.lastWebhookServer = server
	file.lastWebhookAt = Time()

	string who = partyName != "" ? partyName : leaderName + "'s party"
	string content = "**" + who + "** (" + memberCount + "/8) is playing on **" + server + "** in Titanfall 2 Northstar. Come join! (PartyUp)"
	NSHttpPostBody( url, EncodeJSON( { content = content } ) )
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

string function PartyUp_JoinWords( array<string> words )
{
	string out = ""
	foreach ( i, w in words )
		out += ( i > 0 ? " " : "" ) + w
	return out
}

table function PartyUp_StatusTable()
{
	table st = DecodeJSON( PUC_StatusText() )
	if ( !( "steam" in st ) )
		st.steam <- false
	return st
}

string function PUC_StatusText()
{
	#if PARTYUP
		return PartyUp_Status()
	#else
		return "{\"steam\":false,\"error\":\"PartyUp plugin not loaded\"}"
	#endif
}

bool function PUC_Command( string name, string arg )
{
	#if PARTYUP
		return PartyUp_Command( name, arg )
	#else
		return false
	#endif
}

bool function PUC_Say( string message )
{
	#if PARTYUP
		return PartyUp_Say( message )
	#else
		return false
	#endif
}

// Server settings for hosting go straight into the engine through the plugin.
void function PUC_SetServerConVar( string name, string value )
{
	#if PARTYUP
		PartyUp_SetServerConVar( name, value )
	#else
	#endif
}

string function PUC_GetServerConVar( string name )
{
	#if PARTYUP
		return PartyUp_GetServerConVar( name )
	#else
		return "?"
	#endif
}

void function PUC_LocalNotice( string text )
{
	#if PARTYUP
		PartyUp_LocalNotice( text )
	#else
	#endif
}
