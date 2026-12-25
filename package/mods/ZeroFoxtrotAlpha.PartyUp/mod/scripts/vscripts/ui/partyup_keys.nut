untyped
// The party's keys while a menu is open. From a menu, the game only passes on the key for its own
// voice chat (and F1 to F12, but then it never says when they're let go). A key you set for the
// party would do nothing in the lobby, so this finds those keys and listens for them itself.

global function PartyUp_KeysThink
global function PartyUp_HasTalkKey

const string PARTY_TALK = "+partytalk"
// The game's numbers for keys. The first 66 are the ones you type with.
const int PARTY_KEYS_TYPING = 66
const int PARTY_KEY_LEFT_SHIFT = 79
const int PARTY_KEY_RIGHT_SHIFT = 80
const int PARTY_KEY_F1 = 92
const int PARTY_KEY_F12 = 103
const int PARTY_KEYS_ALL = 111 // up to the last mouse button, without the wheel

struct PartyKey
{
	string command
	void functionref( var ) pressed
	void functionref( var ) released
}

struct
{
	table<int, PartyKey> keys
	float lookAt = 0.0
	bool hasTalkKey = false
} file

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

	file.hasTalkKey = false
	for ( int code = 1; code <= PARTY_KEYS_ALL; code++ )
	{
		string command = GetKeyBinding( code ).tolower()
		if ( command == PARTY_TALK )
			file.hasTalkKey = true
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
	if ( ( code >= PARTY_KEY_F1 && code <= PARTY_KEY_F12 ) || command == "party ping" )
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
	if ( code > PARTY_KEYS_TYPING && code != PARTY_KEY_LEFT_SHIFT && code != PARTY_KEY_RIGHT_SHIFT )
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
