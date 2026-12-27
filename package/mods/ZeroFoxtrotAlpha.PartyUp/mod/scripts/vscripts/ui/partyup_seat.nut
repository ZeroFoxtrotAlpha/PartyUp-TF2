untyped
// Split screen, in a hidden copy: player two, three or four. Its menus are never on the screen. It waits
// on an empty page until somebody presses Start, joins the match player one is in, over this PC's own network, does
// what's picked for it in player one's menu (partyup_couch.nut), and goes when they leave.
//
// Nobody signs in here and there's no party: it never gets to a lobby or a server of its own, so nothing
// about your account is read or written.

global function PartyUp_AddSeatMenu
global function PartyUp_IsSeat
global function PartyUp_SeatInit

const float SEAT_TICK = 0.1
const int SEAT_THINK = 5          // every so many ticks, what the party's think loop does for everybody else
const float SEAT_RETRY = 10.0
const float SEAT_BOX = 1.0        // the game's own box says why a connection ended, a moment later
const float SEAT_ARRIVES = 0.4    // what player one's menu changed gets here

struct
{
	var menu
	int player = 0 // 1 in your own game
	string stage = ""
	string size = ""
	string said = ""
	float triedAt = -99.0
	float outSince = -1.0
	bool inside = false
	string to = ""       // where it connected to
	bool moving = false  // player one goes somewhere else, and so do they
} file

// Is this a hidden copy? The plugin knows from the start.
bool function PartyUp_IsSeat()
{
	if ( file.player == 0 )
	{
		table me = PU_Split( "" )
		file.player = "seat" in me ? expect int( me.seat ) : 1
	}
	return file.player > 1
}

void function PartyUp_AddSeatMenu()
{
	if ( !PartyUp_IsSeat() )
		return
	AddMenu( "PartyUpSeatMenu", $"resource/ui/menus/partyup_seat.menu", PartyUp_InitSeatMenu )
}

void function PartyUp_InitSeatMenu()
{
	file.menu = GetMenu( "PartyUpSeatMenu" )
	AddMenuEventHandler( file.menu, eUIEvent.MENU_NAVIGATE_BACK, PartyUp_SeatStay )
}

void function PartyUp_SeatStay()
{
}

void function PartyUp_SeatInit()
{
	AddMenuFooterOption( GetMenu( "InGameMPMenu" ), BUTTON_X, Localize( "#PU_SPLIT_X_LEAVE" ), Localize( "#PU_SPLIT_LEAVE" ), PartyUp_SeatAskLeave )
	thread PartyUp_SeatThink()
}

void function PartyUp_SeatAskLeave( var button )
{
	DialogData dialogData
	dialogData.header = Localize( "#PU_SPLIT_LEAVE_TITLE" )
	dialogData.message = Localize( "#PU_SPLIT_LEAVE_TEXT" )
	AddDialogButton( dialogData, Localize( "#PU_SPLIT_LEAVE" ), PartyUp_SeatLeave )
	AddDialogButton( dialogData, "#CANCEL" )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	AddDialogFooter( dialogData, "#B_BUTTON_CANCEL" )
	OpenDialog( dialogData )
}

void function PartyUp_SeatLeave()
{
	PU_Split( "bye" )
}

// ---------------------------------------------------------------- think loop

void function PartyUp_SeatThink()
{
	int ticks = 0
	for ( ;; )
	{
		wait SEAT_TICK
		PartyUp_MenusBack()
		uiGlobal.announcementVersionSeen = GetConVarInt( "announcementVersion" ) // Northstar's news are for player one
		table me = PU_Split( "me" )
		if ( !( "width" in me ) )
			continue
		PartyUp_SeatStage()
		PartyUp_SeatSize( expect int( me.width ), expect int( me.height ) )
		PartyUp_SeatWay( me )
		PartyUp_SeatOrders( expect array( me[ "do" ] ) )
		ticks++
		if ( ticks % SEAT_THINK != 0 )
			continue
		table st = PartyUp_GetStatus()
		PartyUp_WhereThink( st )
		PartyUp_LoadoutsThink( st )
		PartyUp_LayoutThink()
		PartyUp_SeatSay()
		if ( !IsControllerModeActive() )
			PU_Split( "wake" )
	}
}

// How far it is: 1 its menus are there, 2 it's loading a map, 3 in the lobby, 4 in the match.
void function PartyUp_SeatStage()
{
	string stage = "2"
	if ( !uiGlobal.isLoading && !IsConnected() )
		stage = uiGlobal.activeMenu == null ? "0" : "1"
	else if ( !uiGlobal.isLoading && IsFullyConnected() )
		stage = IsLobby() ? "3" : "4"
	if ( stage == file.stage )
		return
	file.stage = stage
	PU_Split( "stage " + stage )
}

void function PartyUp_SeatSize( int width, int height )
{
	string size = width + " " + height
	if ( width <= 0 || size == file.size || uiGlobal.isLoading )
		return
	file.size = size
	int[2] now = GetScreenSize()
	if ( now[ 0 ] != width || now[ 1 ] != height )
		PartyUp_PictureSize( size + " 1" )
}

// Into the match that player one is in, and back into it if the connection was lost.
void function PartyUp_SeatWay( table me )
{
	bool join = "join" in me && me.join == true
	string to = expect string( me.to )
	if ( file.stage == "3" || file.stage == "4" )
	{
		file.inside = true
		file.outSince = -1.0
		if ( PartyUp_InMainLobby() )
		{
			PartyUp_SeatLeave() // the game's own way out of a private match leads there
		}
		else if ( !file.moving && ( me.way == "none" || ( to != "" && to != file.to ) ) )
		{
			file.moving = true
			ClientCommand( "disconnect" )
		}
		return
	}
	if ( file.stage != "1" )
		return

	if ( file.inside )
	{
		// Out of it. If nothing went wrong, they left.
		if ( file.outSince < 0.0 )
			file.outSince = Time()
		string problem = PartyUp_ErrorDialogText()
		if ( problem == "" && !file.moving && Time() - file.outSince < SEAT_BOX )
			return
		bool left = problem == "" && !file.moving
		printt( "[Party] Out of the match: " + ( left ? "left it" : ( file.moving ? "player one goes somewhere else" : problem ) ) )
		file.inside = false
		file.moving = false
		if ( left && join )
		{
			PartyUp_SeatLeave()
			return
		}
	}
	if ( uiGlobal.activeMenu != file.menu && !IsDialog( uiGlobal.activeMenu ) )
		AdvanceMenu( file.menu )

	if ( !join || ( to == file.to && Time() - file.triedAt < SEAT_RETRY ) )
		return
	file.triedAt = Time()
	file.to = to
	CloseAllDialogs()
	SetConVarString( "platform_user_id", expect string( me.id ) )
	SetConVarString( "party_with", expect string( me[ "with" ] ) )
	PartyUp_LoadoutsRelayJoined( expect string( me.code ) )
	string at = expect string( PU_Split( "way " + to ).at )
	if ( at != "" )
		ClientCommand( "connect " + at )
}

// ---------------------------------------------------------------- what's picked in player one's menu

void function PartyUp_SeatOrders( array orders )
{
	foreach ( entry in orders )
	{
		array<string> words = split( expect string( entry ), " " )
		if ( words.len() == 0 )
			continue
		switch ( words[ 0 ] )
		{
			case "switch":
				ClientCommand( "PrivateMatchSwitchTeams" )
				break
			case "spectate":
				ClientCommand( "PrivateMatchToggleSpectate" )
				break
			case "keep":
				thread PartyUp_SeatKeep()
				break
			case "leave":
				PartyUp_SeatLeave()
				break
			case "set":
				if ( words.len() == 3 )
					PartyUp_SeatSet( words[ 1 ], words[ 2 ] )
				break
		}
	}
}

// Player one's menu is done with this player's loadouts.
void function PartyUp_SeatKeep()
{
	wait SEAT_ARRIVES
	PartyUp_LoadoutsLook()
}

array<string> function PartyUp_SeatSettings()
{
	return [ "gamepad_aim_speed", "gamepad_aim_speed_ads", "gamepad_look_curve", "joy_inverty", "joy_rumble", "gamepad_button_layout",
		"gamepad_buttons_are_southpaw", "gamepad_stick_layout" ]
}

void function PartyUp_SeatSet( string name, string value )
{
	if ( !PartyUp_SeatSettings().contains( name ) )
		return
	SetConVarString( name, value )
	// These two only count once the game has read their file.
	if ( name == "gamepad_stick_layout" )
		ExecCurrentGamepadStickConfig()
	else if ( name == "gamepad_button_layout" || name == "gamepad_buttons_are_southpaw" )
		ExecCurrentGamepadButtonConfig()
	SavePlayerSettings()
	PartyUp_SeatSay()
}

// What player one's menu shows about this player: what the match calls them, and their settings.
void function PartyUp_SeatSay()
{
	table settings = {}
	foreach ( string name in PartyUp_SeatSettings() )
		settings[ name ] <- GetConVarString( name )
	table all = {}
	all.name <- file.stage == "3" || file.stage == "4" ? GetConVarString( "party_couch_name" ) : "" // client/cl_partyup_couch.nut
	all.set <- settings
	string said = EncodeJSON( all )
	if ( said == file.said )
		return
	file.said = said
	PU_Split( "say " + said )
}
