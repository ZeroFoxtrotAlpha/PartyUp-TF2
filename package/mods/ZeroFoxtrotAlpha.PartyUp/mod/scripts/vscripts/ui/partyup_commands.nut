untyped
// PartyUp extra commands and settings (1.2): leader transfer, ready check, kick, party name,
// mute/block, Do Not Disturb, private parties, invite links, quick chat, diagnostics,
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

const string PARTYUP_VERSION = "1.3.0"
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
} file

array<string> function PartyUp_QuickChat()
{
	return [ "Ready!", "Need help!", "Titan ready.", "On my way.", "Regroup!", "Heading back to the lobby.", "One more match?", "GG!" ]
}

array<string> function PartyUp_HelpLines()
{
	return [
		"/p <message> chat | /p invite | /p accept | /p leave | /p stay | /p follow | /p link",
		"/p ready | /p readycheck | /p q <1-8> quick chat | /p lead <name> | /p kick <name> | /p name <party name>",
		"/p mute|unmute <name> | /p block|unblock <name> | /p fav|unfav <name> | /p dnd on|off|favorites | /p private on|off",
		"/p vote A | B | C (leader) | /p vote <number> | /p vote end | /p group save|invite|delete|list <name>",
		"/p mods share|clear (leader) | /p mods (compare with the leader) | /p rejoin | /p keys (key binding tips)",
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
			PartyUp_Send( "READYCHECK", "" )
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

		case "link":
		{
			table st = PartyUp_StatusTable()
			if ( !st.steam || !st.inParty )
			{
				PartyUp_Reply( "Start a party first, then /p link gives you an invite link." )
				return true
			}
			PartyUp_Reply( "Invite link: " + st.link )
			PartyUp_Reply( "Friends open it in a browser or Steam chat while Northstar is running, and they join your party." )
			printt( "[PartyUp] Invite link: " + st.link )
			return true
		}

		case "vote":
		{
			if ( arg == "" )
			{
				table st = PartyUp_StatusTable()
				if ( st.steam && "vote" in st && st.vote != "" )
					PartyUp_Reply( "Current vote: " + st.vote + ". Type /p vote <number>." )
				else
					PartyUp_Reply( "Leader: /p vote Option A | Option B (2 to 5 options). Everyone: /p vote <number>." )
				return true
			}
			if ( onOff == "end" || onOff == "stop" )
				PartyUp_Send( "VOTEEND", "" )
			else if ( arg.find( "|" ) != null )
				PartyUp_Send( "VOTESTART", arg )
			else
				PartyUp_Send( "VOTE", arg )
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

		case "mods":
			PartyUp_ModsCommand( onOff )
			return true

		case "rejoin":
			PartyUp_Send( "REJOIN", "" )
			return true

		case "keys":
		case "binds":
			PartyUp_Reply( "Bind party commands to keys in the console (~), for example:" )
			PartyUp_Reply( "bind F5 \"party readycheck\"  |  bind F6 \"party ready\"  |  bind F7 \"party q 1\"  |  bind F8 \"party menu\"" )
			printt( "[PartyUp] Example key binds: bind F5 \"party readycheck\" ; bind F6 \"party ready\" ; bind F7 \"party q 1\" ; bind F8 \"party menu\"" )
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

// Leader shares their mod list; members compare it with their own.
void function PartyUp_ModsCommand( string action )
{
	table st = PartyUp_StatusTable()
	if ( !st.steam || !st.inParty )
	{
		PartyUp_Reply( "You're not in a party." )
		return
	}

	if ( action == "share" )
	{
		array<string> mods
		foreach ( string name in NSGetModNames() )
		{
			if ( name.find( "Northstar." ) == 0 )
				continue
			foreach ( ModInfo info in NSGetModInformation( name ) )
			{
				if ( info.enabled )
					mods.append( name + "@" + info.version )
			}
		}
		PartyUp_Send( "MODS", PartyUp_JoinList( mods, "," ) )
		return
	}
	if ( action == "clear" || action == "off" )
	{
		PartyUp_Send( "MODS", "" )
		return
	}

	string shared = expect string( st.mods )
	if ( shared == "" )
	{
		PartyUp_Reply( st.leader ? "Share your mod list with /p mods share." : "The leader hasn't shared a mod list. They can with /p mods share." )
		return
	}
	array<string> missing
	array<string> wrongVersion
	foreach ( string entry in split( shared, "," ) )
	{
		var at = entry.find( "@" )
		if ( at == null )
			continue
		string name = entry.slice( 0, expect int( at ) )
		string version = entry.slice( expect int( at ) + 1 )
		bool haveAny = false
		bool haveVersion = false
		foreach ( ModInfo info in NSGetModInformation( name ) )
		{
			if ( !info.enabled )
				continue
			haveAny = true
			if ( info.version == version )
				haveVersion = true
		}
		if ( !haveAny )
			missing.append( name + " " + version )
		else if ( !haveVersion )
			wrongVersion.append( name + " " + version )
	}
	if ( missing.len() == 0 && wrongVersion.len() == 0 )
	{
		PartyUp_Reply( "You have every mod on the leader's list." )
		return
	}
	if ( missing.len() > 0 )
		PartyUp_Reply( "Missing (" + missing.len() + "): " + PartyUp_JoinList( missing, ", " ) )
	if ( wrongVersion.len() > 0 )
		PartyUp_Reply( "Different version (" + wrongVersion.len() + "): " + PartyUp_JoinList( wrongVersion, ", " ) )
	printt( "[PartyUp] Leader's mod list: " + shared )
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
			if ( st.vote != "" )
				lines.append( "Vote: " + st.vote )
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
	if ( file.updateAvailable != "" )
		lines.append( "Update available: PartyUp " + file.updateAvailable )

	foreach ( line in lines )
	{
		printt( "[PartyUp] " + line )
		if ( file.fromChat )
			PUC_LocalNotice( line )
	}
	if ( file.fromChat )
		PUC_LocalNotice( "The same report is in the console and your Northstar log, for bug reports." )
}

// ---------------------------------------------------------------- every think tick (called by partyup_ui.nut)

void function PartyUp_ExtrasThink( table st, bool hadNotice )
{
	if ( !file.updateChecked )
		PartyUp_CheckForUpdate( false )

	if ( !st.steam )
		return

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

void function PUC_LocalNotice( string text )
{
	#if PARTYUP
		PartyUp_LocalNotice( text )
	#else
	#endif
}
