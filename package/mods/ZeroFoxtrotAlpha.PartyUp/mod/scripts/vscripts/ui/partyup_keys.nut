untyped
// The party's keys while a menu is open. From a menu, the game only passes on the key for its own
// voice chat (and F1 to F12, but then it never says when they're let go). A key you set for the
// party would do nothing in the lobby, so this finds those keys and listens for them itself.

global function PartyUp_KeysInit
global function PartyUp_KeysThink
global function PartyUp_HasTalkKey
global function PartyUp_Hint
global function PartyUp_OnInputChange

const string PARTY_TALK = "+partytalk"

struct PartyKey
{
	string command
	void functionref( var ) pressed
	void functionref( var ) released
}

// A page with other words on it for a controller than for a mouse.
struct PageWords
{
	var menu
	void functionref() refresh
}

struct
{
	array<PageWords> pages
	table<int, PartyKey> keys
	float lookAt = 0.0
	bool hasTalkKey = false
} file

void function PartyUp_KeysInit()
{
	AddMenuVarChangeHandler( "isGamepadActive", PartyUp_InputChanged )
}

// The words for what you're playing with right now.
string function PartyUp_Hint( string keyboard, string controller )
{
	return IsControllerModeActive() ? controller : keyboard
}

// Writes a page's words again when you switch between the mouse and a controller on it.
void function PartyUp_OnInputChange( var menu, void functionref() refresh )
{
	if ( !PartyUp_PageIsNew() )
		return
	PageWords page
	page.menu = menu
	page.refresh = refresh
	file.pages.append( page )
}

void function PartyUp_InputChanged()
{
	foreach ( page in file.pages )
	{
		if ( page.menu == uiGlobal.activeMenu )
			page.refresh()
	}
}

// Is there a key for push to talk?
bool function PartyUp_HasTalkKey()
{
	return file.hasTalkKey
}

// Every think tick: now and then, look which keys are the party's.
void function PartyUp_KeysThink()
{
	if ( fabs( Time() - file.lookAt ) < 2.0 )
		return
	file.lookAt = Time()

	table<string, bool> used // what has a key, and which keys have something
	file.hasTalkKey = false
	// From the first key up to the last mouse button, without the wheel.
	for ( int code = KEY_0; code < MOUSE_LEFT + 5; code++ )
	{
		string command = GetKeyBinding( code ).tolower()
		if ( command == PARTY_TALK )
			file.hasTalkKey = true
		if ( command != "" )
		{
			used[ command ] <- true
			used[ "" + code ] <- true
		}
		bool ours = command == PARTY_TALK || command == "party" || command.find( "party " ) == 0
		if ( code in file.keys )
		{
			if ( file.keys[ code ].command == command )
				continue
			PartyUp_KeyReleased( code )
			DeregisterButtonPressedCallback( code, file.keys[ code ].pressed )
			DeregisterButtonReleasedCallback( code, file.keys[ code ].released )
			delete file.keys[ code ]
		}
		if ( ours )
			PartyUp_ListenFor( code, command )
	}
	if ( !GetConVarBool( "party_keys_given" ) && uiGlobal.activeMenu != null && used.len() > 0 )
		PartyUp_GiveKeys( used )
}

// Once: push to talk, ping and mute get a key, or a back button has nothing to press. Only the ones
// you haven't set yourself, on letters that do nothing in the game. If you take one off after that,
// it stays off.
void function PartyUp_GiveKeys( table<string, bool> used )
{
	SetConVarString( "party_keys_given", "1" )
	array<string> commands = [ PARTY_TALK, "party ping", "party togglemic" ]
	array<string> names = [ Localize( "#PU_PUSH_TO_TALK" ), Localize( "#PU_KEYS_PARTY_PING" ), Localize( "#PU_MUTE" ) ]
	array<string> letters = [ "BNJ", "HJU", "MKO" ]
	array<string> given = []
	foreach ( i, command in commands )
	{
		if ( command in used )
			continue
		for ( int l = 0; l < letters[ i ].len(); l++ )
		{
			string letter = letters[ i ].slice( l, l + 1 )
			string code = "" + ( KEY_A + "ABCDEFGHIJKLMNOPQRSTUVWXYZ".find( letter ) )
			if ( code in used )
				continue
			used[ code ] <- true
			ClientCommand( "bind \"" + letter.tolower() + "\" \"" + command + "\"" )
			given.append( Localize( "#PU_KEYS_IS_ON", names[ i ], letter ) )
			break
		}
	}
	if ( given.len() > 0 )
		PU_LocalNotice( Localize( "#PU_KEYS_YOUR_PARTY_HAS_KEYS_NOW", PartyUp_JoinList( given, ", " ) ) )
}

void function PartyUp_ListenFor( int code, string command )
{
	PartyKey key
	key.command = command
	key.pressed = void function( var button ) : ( code )
	{
		PartyUp_KeyPressed( code )
	}
	key.released = void function( var button ) : ( code )
	{
		PartyUp_KeyReleased( code )
	}
	file.keys[ code ] <- key
	RegisterButtonPressedCallback( code, key.pressed )
	RegisterButtonReleasedCallback( code, key.released )
}

void function PartyUp_KeyPressed( int code )
{
	// Without a menu the game runs the key itself. In Key Bindings it may be about to change.
	if ( !( code in file.keys ) || uiGlobal.activeMenu == null || uiGlobal.activeMenu == GetMenu( "MouseKeyboardBindingsMenu" ) || PartyUp_Typing( code ) )
		return
	string command = file.keys[ code ].command
	if ( command == PARTY_TALK )
	{
		PU_Command( "TALK", "1" )
		return
	}
	// The game has run these already, and there's nothing to aim a ping at.
	if ( ( code >= KEY_F1 && code < KEY_F1 + 12 ) || command == "party ping" )
		return
	array<string> words = split( command, " " )
	words.remove( 0 )
	PartyUp_ConCommand( words )
}

void function PartyUp_KeyReleased( int code )
{
	if ( code in file.keys && file.keys[ code ].command == PARTY_TALK )
		PU_Command( "TALK", "0" )
}

// Is this key going into a text box or the chat right now?
bool function PartyUp_Typing( int code )
{
	// The keys you type with come first, up to backspace. The two shifts are next to each other.
	if ( code > KEY_BACKSPACE && code != KEY_RSHIFT - 1 && code != KEY_RSHIFT )
		return false
	var focus = GetFocus()
	if ( focus == null )
		return true // the chat's own text line doesn't count as one of the menu's controls
	string name = Hud_GetHudName( focus ).tolower()
	array<string> boxes = [ "txt", "text", "edit", "search", "chat", "password", "filter" ]
	foreach ( box in boxes )
	{
		if ( name.find( box ) != null )
			return true
	}
	return false
}
