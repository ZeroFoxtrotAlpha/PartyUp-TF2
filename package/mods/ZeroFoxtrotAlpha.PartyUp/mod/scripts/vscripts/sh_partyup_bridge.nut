untyped
// PartyUp's link to the plugin, shared by the menu and in-game scripts, plus the few helpers both
// need. PARTYUP is only defined when PartyUp.dll loaded (mod.json PluginDependencies). Without it
// everything here does nothing, and the menus keep working.

global function PartyUp_GetStatus
global function PartyUp_StripColors
global function PartyUp_IsCommand
global function PartyUp_ListText
global function PartyUp_ListFlag
global function PartyUp_MemberIndex
global function PartyUp_MyIndex
global function PartyUp_LeaderIndex
global function PartyUp_Cut

global function PU_Complete
global function PU_Create
global function PU_Leave
global function PU_AcceptInvite
global function PU_InviteUser
global function PU_RequestFriends
global function PU_GetFriends
global function PU_SetServer
global function PU_Command
global function PU_Say
global function PU_PollNotice
global function PU_PollChat
global function PU_PollEvent
global function PU_LocalNotice
global function PU_SetServerConVar
global function PU_GetServerConVar
global function PU_MicLevel
global function PU_Window
global function PU_OwnServer
global function PU_Keep
global function PU_Kept
global function PU_Shared
global function PU_Couch
global function PU_Proton
global function PU_CanSplit
global function PU_OnlyTheParty
global function PU_Split

struct
{
	string statusText = ""
	table status = {}
	table defaults = {}
} file

// The party as the helper last described it. Many places ask several times a second, so the text
// is only read again when it changed. Every key is always there, so nobody has to check for it.
table function PartyUp_GetStatus()
{
	string text = PartyUp_StatusText()
	if ( text == file.statusText )
		return file.status

	if ( file.defaults.len() == 0 )
		PartyUp_FillDefaults()
	table st = DecodeJSON( text )
	foreach ( key, value in file.defaults )
	{
		// Something else than it should be is no better than nothing.
		if ( !( key in st ) || ( typeof( st[ key ] ) != typeof( value ) && !( typeof( value ) == "int" && typeof( st[ key ] ) == "float" ) ) )
			st[ key ] <- value
	}
	file.status = st
	file.statusText = text
	return st
}

void function PartyUp_FillDefaults()
{
	array<string> flags = [ "steam", "connecting", "inParty", "leader", "private", "streamer", "meReady", "tunnelUp", "meAfk", "discordAlone", "hostSeats" ]
	array<string> texts = [ "error", "me", "leaderName", "server", "serverId", "pass", "invite", "partyName", "helperVersion",
		"dnd", "blocked", "muted", "favorites", "hostMode", "hostKind", "relayStats", "voiceError", "discord",
		"sync", "syncText", "gameOutput", "outputError", "discordAsk", "code", "meId", "leaderId" ]
	array<string> numbers = [ "helperId", "chatCount", "tunnelPort", "netRuns", "inviteMisses", "jamMisses", "waitAhead", "inviteCount",
		"syncRuns", "outputRuns", "peopleCount" ]
	array<string> lists = [ "members", "ids", "shown", "igns", "cards", "songs", "jams", "readyList", "afkList", "waitList", "talking",
		"pings", "notReady", "blockedNames", "mutedNames", "favoriteNames", "people", "netLines", "invitePatches",
		"mics", "speakers", "needsList", "modLists", "outputs", "couchList", "ways" ]
	foreach ( key in flags )
		file.defaults[ key ] <- false
	foreach ( key in texts )
		file.defaults[ key ] <- ""
	foreach ( key in numbers )
		file.defaults[ key ] <- 0
	foreach ( key in lists )
		file.defaults[ key ] <- []
}

// One member's entry in a per-member list of the status, or the empty value.
string function PartyUp_ListText( table st, string key, int index )
{
	array list = expect array( st[ key ] )
	return index >= 0 && index < list.len() ? expect string( list[ index ] ) : ""
}

bool function PartyUp_ListFlag( table st, string key, int index )
{
	array list = expect array( st[ key ] )
	return index >= 0 && index < list.len() && list[ index ] == true
}

// Where someone is in the per-member lists, or -1. By Steam ID: two people can have the same name. The
// name only counts when the helper doesn't tell the IDs.
int function PartyUp_MemberIndex( table st, string id, string name )
{
	array who = expect array( st.ids )
	string wanted = id
	if ( who.len() == 0 )
	{
		who = expect array( st.members )
		wanted = name
	}
	foreach ( i, member in who )
	{
		if ( member == wanted )
			return i
	}
	return -1
}

int function PartyUp_MyIndex( table st )
{
	return PartyUp_MemberIndex( st, expect string( st.meId ), expect string( st.me ) )
}

int function PartyUp_LeaderIndex( table st )
{
	return PartyUp_MemberIndex( st, expect string( st.leaderId ), expect string( st.leaderName ) )
}

// The start of a text that's too long for its place. Never cuts a letter like "é" in half: the rest
// of it wouldn't be valid text anymore.
string function PartyUp_Cut( string text, int most )
{
	if ( text.len() <= most )
		return text
	int end = most
	while ( end > 0 )
	{
		var c = text[ end ]
		if ( ( expect int( c ) & 0xC0 ) != 0x80 )
			break
		end--
	}
	return text.slice( 0, end ) + "..."
}

// Titanfall text color codes: "^" and eight hex digits. Server names often carry them; they're
// dropped from PartyUp's own messages.
string function PartyUp_StripColors( string text )
{
	if ( text.find( "^" ) == null )
		return text
	string hex = "0123456789abcdefABCDEF"
	string out = ""
	int i = 0
	while ( i < text.len() )
	{
		if ( text.slice( i, i + 1 ) == "^" && i + 9 <= text.len() )
		{
			bool code = true
			for ( int j = i + 1; j < i + 9 && code; j++ )
				code = hex.find( text.slice( j, j + 1 ) ) != null
			if ( code )
			{
				i += 9
				continue
			}
		}
		out += text.slice( i, i + 1 )
		i++
	}
	return out
}

// "/p <text>": a command, or a message for the party? Words people also start a message with
// ("back in 5", "leave it") only count as a command on their own.
bool function PartyUp_IsCommand( string text )
{
	array<string> words = split( text, " " )
	if ( words.len() == 0 )
		return true
	string first = words[ 0 ].tolower()
	array<string> alone = [ "invite", "accept", "leave", "stay", "follow", "back", "open", "keys", "update", "settings", "menu", "ping", "wheel" ]
	array<string> always = [ "help", "?", "ready", "r", "unready", "notready", "lead", "leader", "kick", "name", "mute", "unmute",
		"block", "unblock", "fav", "unfav", "q", "quick", "host", "unhost", "find", "servers", "switch", "rejoin", "rejoinmatch", "sync",
		"inviterecent", "invitelast", "steaminvite", "jam", "dnd", "private", "sounds", "compact", "streamer", "colorblind", "delay",
		"voice", "afk", "netcheck", "network", "diag", "status" ]
	return always.contains( first ) || ( words.len() == 1 && alone.contains( first ) )
}

// ---------------------------------------------------------------- the plugin

string function PartyUp_StatusText()
{
	#if PARTYUP
		return PartyUp_Status()
	#else
		return "{\"steam\":false,\"error\":\"#PU_ISNT_COMPLETE\"}"
	#endif
}

// The scripts are here, but the plugin isn't. Nothing works then, and the Party page says so.
bool function PU_Complete()
{
	#if PARTYUP
		return true
	#else
		return false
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

bool function PU_InviteUser( string steamId )
{
	#if PARTYUP
		return PartyUp_InviteUser( steamId )
	#else
		return false
	#endif
}

bool function PU_RequestFriends()
{
	#if PARTYUP
		return PartyUp_RequestFriends()
	#else
		return false
	#endif
}

string function PU_GetFriends()
{
	#if PARTYUP
		return PartyUp_GetFriends()
	#else
		return ""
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

bool function PU_Command( string name, string arg = "" )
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

string function PU_PollChat()
{
	#if PARTYUP
		return PartyUp_PollChat()
	#else
		return ""
	#endif
}

string function PU_PollEvent()
{
	#if PARTYUP
		return PartyUp_PollEvent()
	#else
		return ""
	#endif
}

// A line in the party chat and on the Party page that only this player sees.
void function PU_LocalNotice( string text )
{
	#if PARTYUP
		PartyUp_LocalNotice( PartyUp_StripColors( text ) )
	#else
	#endif
}

// Server settings for hosting go straight into the engine through the plugin.
void function PU_SetServerConVar( string name, string value )
{
	#if PARTYUP
		PartyUp_SetServerConVar( name, value )
	#else
	#endif
}

string function PU_GetServerConVar( string name )
{
	#if PARTYUP
		return PartyUp_GetServerConVar( name )
	#else
		return ""
	#endif
}

// The microphone's level while the Voice Chat page is open: 0 to 100, and 1000 more if it's loud
// enough to be sent. Only the menu scripts can ask.
int function PU_MicLevel()
{
	#if PARTYUP && UI
		return PartyUp_MicLevel()
	#else
		return 0
	#endif
}

// The display mode the game doesn't have itself: "borderless", "windowed" or "fullscreen" changes
// it, "fit <width> <height>" says how big the picture is. Always returns
// "<borderless or game> <monitor width> <monitor height> <1 if Windows scales it>".
string function PU_Window( string change = "" )
{
	#if PARTYUP && UI
		return PartyUp_Window( change )
	#else
		return ""
	#endif
}

// A text that's still there after loading mods, which starts the menu scripts over. Only for the
// names the plugin knows.
bool function PU_Keep( string name, string text )
{
	#if PARTYUP && UI
		return PartyUp_Keep( name, text )
	#else
		return false
	#endif
}

string function PU_Kept( string name )
{
	#if PARTYUP && UI
		return PartyUp_Kept( name )
	#else
		return ""
	#endif
}

// One of the settings the PartyUp Manager has, too: "" if it was never set. With a value, it's
// changed first.
string function PU_Shared( string name, string value = "" )
{
	#if PARTYUP && UI
		return PartyUp_Shared( name, value )
	#else
		return ""
	#endif
}

// Are you on a Steam Deck, or in Steam's Game Mode?
bool function PU_Couch()
{
	#if PARTYUP && UI
		return PartyUp_Couch()
	#else
		return false
	#endif
}

// Is this Linux?
bool function PU_Proton()
{
	#if PARTYUP && UI
		return PartyUp_Proton()
	#else
		return false
	#endif
}

// Can this game split its screen?
bool function PU_CanSplit()
{
	#if PARTYUP && UI
		return PartyUp_CanSplit()
	#else
		return false
	#endif
}

// Your match: only your party gets in, or everybody again. False if that can't be done.
bool function PU_OnlyTheParty( bool on )
{
	#if PARTYUP && UI
		return PartyUp_OnlyTheParty( on )
	#else
		return !on
	#endif
}

// Split screen: a few words to the plugin, and its answer (plugin/src/split/mod.rs).
table function PU_Split( string words )
{
	string text = "{}"
	#if PARTYUP
		text = PartyUp_Split( words )
	#endif
	return DecodeJSON( text )
}

// Is the server you're on, or that's just starting, one of your own? In the main menu and on anyone
// else's server it isn't.
bool function PU_OwnServer()
{
	#if PARTYUP && UI
		return PartyUp_OwnServer()
	#else
		return false
	#endif
}
