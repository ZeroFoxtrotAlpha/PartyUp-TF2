untyped
// Where you are, and what that place is called. The party follows by server name, so the same
// server has to have the same name everywhere: in Northstar's list, in the game, and on every PC.

global function PartyUp_WhereThink
global function PartyUp_WhereInit
global function PartyUp_CurrentServer
global function PartyUp_InRemoteGame
global function PartyUp_InTheirMatch
global function PartyUp_InOwnMatch
global function PartyUp_KnowsOwnServer
global function PartyUp_ListName
global function PartyUp_SameServer
global function PartyUp_ShownServer
global function PartyUp_LeaderHosts
global function PartyUp_InMainLobby
global function PartyUp_InPrivateLobby
global function PartyUp_LevelCount

global const string PARTY_PRIVATE_MATCH = "Private Match" // what the party calls the leader's own match

const int LIST_NAME_MOST = 63 // Northstar's server list cuts names off here
const float OWN_CHECK = 3.0

struct
{
	// Names already worked out: this is asked many times a second.
	string rawName = ""
	string listName = ""
	// The plugin said something about your own server that can't be true, so it's not asked again.
	bool ownBroken = false
	float ownWrongAt = -1.0
	// How many maps have loaded, and the last one that was a private match lobby. The game says "not a
	// private match" in there too, for the last seconds before the match starts.
	int levels = 0
	int privateLevel = -1
	int privateSeen = 0
	var startButton = null
	bool startLocked = false
} file

// ---------------------------------------------------------------- names

// A server's name the way it is in Northstar's list. In the game it's complete, and special letters
// are still written as \u and four digits.
string function PartyUp_ListName( string name )
{
	if ( name == file.rawName )
		return file.listName
	string out = name.find( "\\u" ) == null ? name : PartyUp_PlainLetters( name )
	if ( out.len() > LIST_NAME_MOST )
	{
		// Not in the middle of a letter that takes several bytes.
		int end = LIST_NAME_MOST
		while ( end > 0 )
		{
			var c = out[ end ]
			if ( ( expect int( c ) & 0xC0 ) != 0x80 )
				break
			end--
		}
		out = out.slice( 0, end )
	}
	out = StringReplace( StringReplace( StringReplace( out, "\n", " ", true ), "\r", " ", true ), "\t", " ", true )
	file.rawName = name
	file.listName = strip( out )
	return file.listName
}

bool function PartyUp_SameServer( string a, string b )
{
	return a == b || PartyUp_ListName( a ) == PartyUp_ListName( b )
}

// "\u00e9" to "é", as Northstar does it for its list.
string function PartyUp_PlainLetters( string text )
{
	string out = ""
	int i = 0
	while ( i < text.len() )
	{
		int code = text.slice( i, minint( i + 2, text.len() ) ) == "\\u" ? PartyUp_HexNumber( text, i + 2 ) : -1
		if ( code <= 0 )
		{
			out += text.slice( i, i + 1 )
			i++
			continue
		}
		if ( code < 0x80 )
			out += format( "%c", code )
		else if ( code < 0x800 )
			out += format( "%c%c", 0xC0 | ( code >> 6 ), 0x80 | ( code & 0x3F ) )
		else
			out += format( "%c%c%c", 0xE0 | ( code >> 12 ), 0x80 | ( ( code >> 6 ) & 0x3F ), 0x80 | ( code & 0x3F ) )
		i += 6
	}
	return out
}

// Four hex digits from here on, or -1.
int function PartyUp_HexNumber( string text, int from )
{
	if ( from + 4 > text.len() )
		return -1
	string hex = "0123456789abcdef"
	int number = 0
	for ( int i = from; i < from + 4; i++ )
	{
		var digit = hex.find( text.slice( i, i + 1 ).tolower() )
		if ( digit == null )
			return -1
		number = number * 16 + expect int( digit )
	}
	return number
}

// For a sentence: "Joining ...", "You left ...".
string function PartyUp_ShownServer( string name )
{
	if ( name == PARTY_PRIVATE_MATCH )
		return Localize( "#PU_WHERE_THE_PRIVATE_MATCH" )
	string shown = PartyUp_StripColors( name )
	// A color at the very end that the list cut off.
	for ( int i = 1; name.len() > LIST_NAME_MOST - 4 && i < 9 && i <= shown.len(); i++ )
	{
		if ( shown.slice( shown.len() - i, shown.len() - i + 1 ) != "^" )
			continue
		shown = shown.slice( 0, shown.len() - i )
		break
	}
	return strip( shown )
}

// ---------------------------------------------------------------- where you are

// Counts up with every map that loads, lobbies included.
int function PartyUp_LevelCount()
{
	return file.levels
}

void function PartyUp_LevelStarts()
{
	file.levels++
	file.privateSeen = 0
}

// In a private match lobby, yours or the leader's.
bool function PartyUp_InPrivateLobby()
{
	return IsConnected() && IsLobby() && ( GetMenuVarBool( "isPrivateMatch" ) || file.privateLevel == file.levels )
}

// In your own lobby. It always runs on this PC, so someone else's never counts, whatever the game
// says while it's loading.
bool function PartyUp_InMainLobby()
{
	return IsConnected() && IsLobby() && !PartyUp_InPrivateLobby() && ( file.ownBroken || PU_OwnServer() )
}

// The server others could follow you to, or "". Your own private match counts while you host it for
// the party. Northstar still has the name of the last server you were on then, so it isn't asked.
string function PartyUp_CurrentServer()
{
	if ( !IsConnected() )
		return ""
	// The main lobby is the player's own local server, which friends can't join.
	if ( IsLobby() && !PartyUp_InPrivateLobby() )
		return ""
	if ( PartyUp_InOwnMatch() )
		return PartyUp_GetStatus().hostMode != "" ? PARTY_PRIVATE_MATCH : ""
	return PartyUp_ListName( GetConVarString( "ns_server_name" ) )
}

// In someone's game (a private match lobby or a match), not our own main lobby.
bool function PartyUp_InRemoteGame()
{
	return IsConnected() && ( !IsLobby() || PartyUp_InPrivateLobby() )
}

// The leader hosts a private match, which we reach through the party. When they shared a server
// list ID they're on a public server instead, even if hosting was left on.
bool function PartyUp_LeaderHosts( table st )
{
	if ( PartyUp_IsSeat() )
		return true // player one does, and there's nowhere else to go
	return st.inParty == true && st.hostKind == "relay" && st.serverId == ""
}

// In a private match lobby, match or campaign level that runs on this PC.
bool function PartyUp_InOwnMatch()
{
	return !file.ownBroken && PartyUp_InRemoteGame() && PU_OwnServer()
}

// In somebody else's.
bool function PartyUp_InTheirMatch()
{
	return PartyUp_InRemoteGame() && !PartyUp_InOwnMatch()
}

bool function PartyUp_KnowsOwnServer()
{
	return !file.ownBroken
}

void function PartyUp_WhereInit()
{
	AddUICallback_OnLevelInit( PartyUp_LevelStarts )
	if ( !( "PrivateLobbyMenu" in uiGlobal.menus ) || !Hud_HasChild( GetMenu( "PrivateLobbyMenu" ), "StartMatchButton" ) )
		return
	file.startButton = Hud_GetChild( GetMenu( "PrivateLobbyMenu" ), "StartMatchButton" )
	Hud_AddEventHandler( file.startButton, UIE_CLICK, PartyUp_StartMatchClicked )
}

void function PartyUp_WhereThink( table st )
{
	// Twice in a row, so what's left over from the map before doesn't count.
	bool inside = !uiGlobal.isLoading && IsConnected() && IsFullyConnected() && IsLobby()
	file.privateSeen = inside && GetMenuVarBool( "isPrivateMatch" ) ? file.privateSeen + 1 : 0
	if ( file.privateSeen >= 2 )
		file.privateLevel = file.levels

	// The main lobby always runs on this PC. If the plugin says otherwise, it's reading the wrong
	// place, and the server's name has to do.
	bool wrong = !file.ownBroken && inside && !PartyUp_InPrivateLobby() && !PU_OwnServer()
	if ( !wrong )
	{
		file.ownWrongAt = -1.0
	}
	else if ( file.ownWrongAt < 0.0 )
	{
		file.ownWrongAt = Time()
	}
	else if ( Time() - file.ownWrongAt > OWN_CHECK )
	{
		file.ownBroken = true
		printt( "[Party] Can't tell your own server from others here, so its name is used instead." )
	}

	// Start Match in the leader's private lobby is the leader's to press.
	if ( file.startButton == null )
		return
	bool lock = !st.leader && PartyUp_LeaderHosts( st ) && PartyUp_InPrivateLobby() && !PartyUp_InOwnMatch()
	if ( lock || file.startLocked )
		Hud_SetLocked( file.startButton, lock )
	file.startLocked = lock
}

void function PartyUp_StartMatchClicked( var button )
{
	if ( file.startLocked )
		PartyUp_ShowLeaderOnly()
}
