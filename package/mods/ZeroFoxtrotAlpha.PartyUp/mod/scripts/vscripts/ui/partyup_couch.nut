untyped
// Everybody who plays on this screen, in the lobby. There's one menu for all of them: yours.
//
// Every controller moves through it. What the others press comes here first (plugin/src/split/pads.rs):
// some buttons are about them, like Switch Teams, and some are only yours, like Start Match, unless you
// share them (Party Settings > Split Screen).
//
// Picking somebody in the team list opens their page: loadouts, controller settings, team, and leaving.
// Only their controller works there. For the loadouts it opens the game's own pages. What's changed on
// them goes to that player, and never to you (server/sv_partyup_couch.nut).

global function PartyUp_AddCouchMenu
global function PartyUp_CouchInit
global function PartyUp_CouchTell
global function PartyUp_CouchFrame
global function PartyUp_CouchEdits
global function PartyUp_CouchNames
global function PartyUp_CouchLetsGo
global function PartyUp_CouchNoRoom

const float COUCH_HINT = 4.0
const int COUCH_MOST = 4
const int COUCH_IN_LOBBY = 3 // how far a hidden copy is (partyup_seat.nut)

struct CouchPlayer
{
	int player
	string code // what the match knows them by
	string name
	bool pad
	int stage
}

struct
{
	array<CouchPlayer> others
	string coming = "" // who's on their way
	bool answered = false // the question before a match they can't come to
	bool alone = false
	bool open = false  // somebody can join now
	int most = COUCH_MOST // what this PC can take
	string hint = ""
	float hintAt = -99.0
	table<var, string> labels // what's written over the team list, and next to Start Match
	var joinLabel
	var hintLabel

	// What was held in the last frame.
	bool a = false
	bool enter = false
	bool click = false

	// Somebody's page.
	var menu
	var description
	table<var, string> help
	int page = 0
	string code = ""
	string next = ""       // which loadouts to open as soon as the match knows whose they are
	bool given = false     // it does
	bool shown = false     // the menus have their loadouts right now, not yours
	var titled = null
	table<string, string> pairs
	table<string, string> settings // the page's settings, the way they were last sent
} file

// The page's settings, and the game's own.
table<string, string> function PartyUp_CouchSettings()
{
	if ( file.pairs.len() == 0 )
	{
		file.pairs[ "party_couch_aim" ] <- "gamepad_aim_speed"
		file.pairs[ "party_couch_ads" ] <- "gamepad_aim_speed_ads"
		file.pairs[ "party_couch_curve" ] <- "gamepad_look_curve"
		file.pairs[ "party_couch_invert" ] <- "joy_inverty"
		file.pairs[ "party_couch_rumble" ] <- "joy_rumble"
		file.pairs[ "party_couch_buttons" ] <- "gamepad_button_layout"
		file.pairs[ "party_couch_south" ] <- "gamepad_buttons_are_southpaw"
		file.pairs[ "party_couch_sticks" ] <- "gamepad_stick_layout"
	}
	return file.pairs
}

void function PartyUp_CouchInit()
{
	var lobby = GetMenu( "PrivateLobbyMenu" )
	if ( !Hud_HasChild( lobby, "PartyUpJoin" ) || !Hud_HasChild( lobby, "PartyUpHint" ) )
		return // another mod's lobby
	file.joinLabel = Hud_GetChild( lobby, "PartyUpJoin" )
	file.hintLabel = Hud_GetChild( lobby, "PartyUpHint" )
}

// ---------------------------------------------------------------- who's there

// `now`: what the plugin says. `open`: this is a lobby where players can join.
void function PartyUp_CouchTell( table now, bool open )
{
	array<CouchPlayer> others
	foreach ( entry in expect array( now.players ) )
	{
		table one = expect table( entry )
		CouchPlayer other
		other.player = expect int( one.player )
		other.code = expect string( one.code )
		other.pad = one.pad == true
		other.stage = expect int( one.stage )
		other.name = PartyUp_SplitName( other.player )
		if ( other.stage >= COUCH_IN_LOBBY )
		{
			table said = PU_Split( "said " + other.player )
			if ( "name" in said && said.name != "" )
				other.name = expect string( said.name ) // the match may have changed it a little
		}
		others.append( other )
	}
	file.others = others
	file.most = expect int( now.most )
	file.open = open && others.len() + 1 < file.most
	foreach ( entry in expect array( now.news ) )
	{
		table item = expect table( entry )
		string what = expect string( item.what )
		if ( ( what == "left" || what == "lost" ) && item.code != "" && IsConnected() )
			ClientCommand( "PartyUp_Gone " + item.code ) // the match doesn't know yet
		PartyUp_CouchNews( what, expect int( item.player ), expect string( item.more ) )
	}
	PartyUp_CouchLabel( file.joinLabel, PartyUp_CouchJoinText() )
	PartyUp_CouchLabel( file.hintLabel, PartyUp_CouchHint() )
}

void function PartyUp_CouchLabel( var label, string text )
{
	if ( label == null || ( label in file.labels && file.labels[ label ] == text ) )
		return
	file.labels[ label ] <- text
	Hud_SetText( label, text )
	Hud_SetVisible( label, text != "" )
}

CouchPlayer ornull function PartyUp_CouchPlayer( int player )
{
	foreach ( CouchPlayer other in file.others )
	{
		if ( other.player == player )
			return other
	}
	return null
}

void function PartyUp_CouchNews( string what, int player, string more )
{
	string name = player > 1 ? PartyUp_SplitName( player ) : ""
	string text = ""
	switch ( what )
	{
		case "yours":
			text = Localize( "#PU_SPLIT_THIS_ONE_IS_YOURS" )
			break
		case "coming":
			file.coming = name
			return
		case "joined":
			file.coming = ""
			text = Localize( "#PU_SPLIT_JOINED", name )
			break
		case "left":
			file.coming = ""
			text = Localize( "#PU_SPLIT_LEFT", name )
			break
		case "lost":
			text = Localize( "#PU_SPLIT_LOST", name )
			break
		case "unplugged":
			text = Localize( "#PU_SPLIT_UNPLUGGED", name )
			break
		case "plugged in":
			text = Localize( "#PU_SPLIT_PLUGGED_IN", name )
			break
		case "full":
			text = Localize( "#PU_SPLIT_FULL" )
			break
		case "not now":
			text = PartyUp_SplitNoRoom()
			if ( text == "" )
				text = Localize( "#PU_SPLIT_ONLY_IN_THE_LOBBY" )
			break
		case "no room":
			file.coming = ""
			PartyUp_SplitProblem( PartyUp_CouchNoRoom( file.most, more ) )
			return
		case "no picture":
			file.coming = ""
			PartyUp_SplitProblem( Localize( "#PU_SPLIT_NO_PICTURE" ) )
			return
		case "broken":
			file.coming = ""
			PartyUp_SplitProblem( Localize( "#PU_SPLIT_DIDNT_START" ) )
			return
	}
	if ( text == "" )
		return
	if ( GetConVarBool( "party_sounds" ) )
		EmitUISound( what == "joined" || what == "plugged in" ? "UI_Networks_Invitation_Accepted" : "Menu.Accept" )
	PU_LocalNotice( text )
}

// Why this PC can't take more than `most`.
string function PartyUp_CouchNoRoom( int most, string why )
{
	if ( why == "now" )
		return Localize( "#PU_SPLIT_NO_MEMORY" )
	string because = Localize( "#PU_SPLIT_SHORT_MEMORY" )
	if ( why == "graphics" )
		because = Localize( "#PU_SPLIT_SHORT_GRAPHICS" )
	else if ( why == "processor" )
		because = Localize( "#PU_SPLIT_SHORT_PROCESSOR" )
	else if ( why == "speed" )
		because = Localize( "#PU_SPLIT_SHORT_SPEED" )
	if ( most < 2 )
		return Localize( "#PU_SPLIT_NOT_HERE", because )
	return Localize( "#PU_SPLIT_UP_TO", most, because )
}

// Over the team list: that somebody can join, or who's on their way.
string function PartyUp_CouchJoinText()
{
	if ( file.coming != "" )
		return Localize( "#PU_SPLIT_COMING", file.coming )
	if ( !file.open || ( GetUIPlayer() != null && GetPersistentVar( "privateMatchState" ) == 1 ) ) // the game says there that you're a spectator
		return ""
	if ( file.most < COUCH_MOST )
		return Localize( "#PU_SPLIT_PRESS_START_UP_TO", file.most )
	return Localize( "#PU_SPLIT_PRESS_START" )
}

// ---------------------------------------------------------------- where they can't come along

// "Alex and Sam"
string function PartyUp_CouchNames()
{
	string names = ""
	foreach ( i, CouchPlayer other in file.others )
	{
		if ( i > 0 )
			names = Localize( i == file.others.len() - 1 ? "#PU_SPLIT_AND" : "#PU_SPLIT_COMMA", names, other.name )
		else
			names = other.name
	}
	return names
}

// Before a match where only you can play: a public server wants an account from everybody, and a host with an
// older PartyUp doesn't know about couches. Asks, and waits for the answer. True: off you go, alone.
bool function PartyUp_CouchLetsGo( string why )
{
	if ( file.others.len() == 0 )
		return true
	string text = Localize( why, PartyUp_CouchNames() )
	if ( uiGlobal.activeMenu == null )
	{
		PU_LocalNotice( text )
		return false
	}
	CloseAllDialogs()
	file.answered = false
	file.alone = false
	DialogData dialogData
	dialogData.header = Localize( "#PU_SPLIT_ALONE" )
	dialogData.message = text
	AddDialogButton( dialogData, Localize( "#PU_SPLIT_JOIN_ALONE" ), PartyUp_CouchAlone )
	AddDialogButton( dialogData, Localize( "#PU_STAY_HERE" ), PartyUp_CouchTogether )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	AddDialogFooter( dialogData, "#B_BUTTON_BACK" )
	OpenDialog( dialogData )
	while ( !file.answered && uiGlobal.activeMenu != null && IsDialog( uiGlobal.activeMenu ) )
		WaitFrame()
	WaitFrame() // the button closes the box first
	if ( !file.alone )
		return false
	foreach ( CouchPlayer other in file.others )
		PU_Split( "remove " + other.player )
	return true
}

void function PartyUp_CouchAlone()
{
	file.answered = true
	file.alone = true
}

void function PartyUp_CouchTogether()
{
	file.answered = true
}

// ---------------------------------------------------------------- one menu for everybody

void function PartyUp_CouchSay( string text )
{
	file.hint = text
	file.hintAt = Time()
}

// Why nothing happened, or what selecting somebody does.
string function PartyUp_CouchHint()
{
	if ( file.hint != "" && fabs( Time() - file.hintAt ) < COUCH_HINT )
		return file.hint
	file.hint = ""
	if ( file.others.len() == 0 || uiGlobal.activeMenu != GetMenu( "PrivateLobbyMenu" ) )
		return ""
	int line = PartyUp_CouchLine( GetFocus() )
	if ( line == 0 )
		return ""
	return Localize( "#PU_SPLIT_PICK", expect CouchPlayer( PartyUp_CouchPlayer( line ) ).name )
}

// Whose loadouts the menus have right now: 0 for your own.
int function PartyUp_CouchEdits()
{
	return file.shown ? file.page : 0
}

// Every frame.
void function PartyUp_CouchFrame()
{
	PartyUp_CouchPageThink()
	bool a = InputIsButtonDown( BUTTON_A )
	bool enter = InputIsButtonDown( KEY_ENTER )
	bool click = InputIsButtonDown( MOUSE_LEFT )
	if ( file.others.len() > 0 && !uiGlobal.isLoading && PartyUp_InPrivateLobby() )
	{
		foreach ( entry in expect array( PU_Split( "turn " + PartyUp_CouchTurn() ).asks ) )
		{
			table ask = expect table( entry )
			PartyUp_CouchAsk( expect int( ask.player ), expect string( ask.button ) )
		}
		if ( uiGlobal.activeMenu == GetMenu( "PrivateLobbyMenu" ) && ( ( a && !file.a ) || ( enter && !file.enter ) || ( !click && file.click ) ) )
		{
			var focus = GetFocus()
			int line = PartyUp_CouchLine( focus )
			if ( line > 0 && ( !file.click || click || PartyUp_CouchPointsAt( focus ) ) )
				PartyUp_CouchOpen( line, "" )
		}
	}
	file.a = a
	file.enter = enter
	file.click = click
}

// Whose menu is on the screen.
string function PartyUp_CouchTurn()
{
	var menu = uiGlobal.activeMenu
	bool dialog = menu != null && IsDialog( menu )
	if ( file.page > 0 )
		return dialog ? "shared" : string( file.page )
	var lobby = GetMenu( "PrivateLobbyMenu" )
	if ( menu == lobby )
		return "everybody"
	if ( !GetConVarBool( "party_split_share" ) )
		return "1"
	if ( dialog )
		menu = GetTopNonDialogMenu()
	if ( menu == lobby )
		return "shared"
	array<string> shared = [ "ModesMenu", "MapsMenu", "MatchSettingsMenu", "CustomMatchSettingsCategoryMenu", "CustomMatchSettingsMenu" ]
	foreach ( string name in shared )
	{
		if ( name in uiGlobal.menus && menu == GetMenu( name ) )
			return "shared"
	}
	return "1"
}

// Somebody else pressed a button in the lobby. Moving around already worked.
void function PartyUp_CouchAsk( int player, string button )
{
	bool share = GetConVarBool( "party_split_share" )
	switch ( button )
	{
		case "A":
			PartyUp_CouchPressed( player, share )
			return
		case "B":
			if ( share )
				PU_Split( "press B" )
			else
				PartyUp_CouchSay( Localize( "#PU_SPLIT_LEAVE_HERE", PartyUp_SplitName( player ) ) )
			return
		case "Y":
			if ( GetGamemodeVarOrUseValue( PrivateMatch_GetSelectedMode(), "max_teams", "2" ) != "2" )
			{
				PartyUp_CouchSay( Localize( "#PU_UI_NO_TEAMS_TO_SWITCH" ) )
				return
			}
			EmitUISound( "Menu_GameSummary_ScreenSlideIn" )
			PU_Split( "do " + player + " switch" )
			return
		case "RB":
			PU_Split( "do " + player + " spectate" )
			return
		case "X":
		case "LB":
		case "BACK":
			PartyUp_CouchSay( Localize( "#PU_SPLIT_ONLY_PLAYER_ONE" ) )
			return
	}
}

// A, on whatever is selected.
void function PartyUp_CouchPressed( int player, bool share )
{
	var focus = GetFocus()
	int line = PartyUp_CouchLine( focus )
	if ( line > 0 )
	{
		PartyUp_CouchOpen( line, "" )
		return
	}
	string name = focus == null ? "" : Hud_GetHudName( focus )
	if ( name == "ButtonRow1x0" )
		PartyUp_CouchOpen( player, "pilot" )
	else if ( name == "ButtonRow1x1" )
		PartyUp_CouchOpen( player, "titan" )
	else if ( name == "ButtonRow4x0" )
		PartyUp_CouchOpen( player, "" )
	else if ( share && ( name == "StartMatchButton" || name.find( "ButtonRow0x" ) == 0 ) )
		PU_Split( "press A" )
	else
		PartyUp_CouchSay( Localize( name != "StartMatchButton" ? "#PU_SPLIT_ONLY_PLAYER_ONE" : ( PartyUp_SplitWay() == "friend" ? "#PU_SPLIT_LEADER_STARTS_IT" : "#PU_SPLIT_PLAYER_ONE_STARTS_IT" ) ) )
}

// Which of them this line of the team list is, or 0.
int function PartyUp_CouchLine( var item )
{
	if ( item == null || file.others.len() == 0 || Hud_GetHudName( item ) != "PlayerListEntry" )
		return 0
	string name = Hud_GetUTF8Text( item )
	foreach ( CouchPlayer other in file.others )
	{
		if ( other.name == name )
			return other.player
	}
	return 0
}

// The mouse can be somewhere else than on what's selected.
bool function PartyUp_CouchPointsAt( var item )
{
	table at = PU_Split( "cursor" )
	if ( !( "x" in at ) )
		return true
	int x = expect int( at.x )
	int y = expect int( at.y )
	local corner = item.GetAbsPos()
	return x >= corner[ 0 ] && y >= corner[ 1 ] && x < corner[ 0 ] + item.GetWidth() && y < corner[ 1 ] + item.GetHeight()
}

// ---------------------------------------------------------------- somebody's page

void function PartyUp_AddCouchMenu()
{
	PartyUp_AddMenu( "PartyUpCouchMenu", $"resource/ui/menus/partyup_couch.menu", $"resource/ui/menus/partyup_couch_large.menu", PartyUp_InitCouchMenu )
}

void function PartyUp_InitCouchMenu()
{
	file.menu = GetMenu( "PartyUpCouchMenu" )
	file.description = Hud_GetChild( file.menu, "Description" )
	PartyUp_CouchItem( "BtnPilot", Localize( "#MENU_PILOT_LOADOUTS" ), Localize( "#PU_COUCH_PILOT_HELP" ), PartyUp_CouchPilot )
	PartyUp_CouchItem( "BtnTitan", Localize( "#MENU_TITAN_LOADOUTS" ), Localize( "#PU_COUCH_TITAN_HELP" ), PartyUp_CouchTitan )
	PartyUp_CouchItem( "BtnTeam", Localize( "#SWITCH_TEAMS" ), Localize( "#PU_COUCH_TEAM_HELP" ), PartyUp_CouchTeam )
	PartyUp_CouchItem( "BtnLeave", Localize( "#PU_SPLIT_LEAVE" ), Localize( "#PU_COUCH_LEAVE_HELP" ), PartyUp_CouchLeave )
	// The game's own words for its own settings.
	PartyUp_CouchItem( "SwchAim", Localize( "#LOOK_SENSITIVITY" ), Localize( "#GAMEPAD_MENU_SENSITIVITY_DESC" ) )
	PartyUp_CouchItem( "SwchAds", Localize( "#LOOK_SENSITIVITY_ADS" ), Localize( "#GAMEPAD_MENU_SENSITIVITY_ADS_DESC" ) )
	PartyUp_CouchItem( "SwchCurve", Localize( "#LOOKSTICK_AIMING" ), Localize( "#GAMEPAD_MENU_LOOK_AIMING_DESC" ) )
	PartyUp_CouchItem( "SwchInvert", Localize( "#LOOK_INVERT" ), Localize( "#GAMEPAD_MENU_INVERT_DESC" ) )
	PartyUp_CouchItem( "SwchRumble", Localize( "#VIBRATION" ), Localize( "#GAMEPAD_MENU_VIBRATION_DESC" ) )
	PartyUp_CouchItem( "SwchButtons", Localize( "#BUTTON_LAYOUT" ), Localize( "#PU_COUCH_BUTTONS_HELP" ) )
	PartyUp_CouchItem( "SwchSouth", Localize( "#SOUTHPAW" ), Localize( "#BUTTON_SOUTHPAW_ENABLED_DESC" ) )
	PartyUp_CouchItem( "SwchSticks", Localize( "#STICK_LAYOUT" ), Localize( "#PU_COUCH_STICKS_HELP" ) )
	PartyUp_OnMenu( file.menu, eUIEvent.MENU_OPEN, PartyUp_CouchOpened )
	PartyUp_Footer( file.menu, BUTTON_A, "#A_BUTTON_SELECT" )
	PartyUp_Footer( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
}

void function PartyUp_CouchItem( string name, string label, string help, void functionref( var ) func = null )
{
	var item = Hud_GetChild( file.menu, name )
	PartyUp_WideText( item, label )
	file.help[ item ] <- help
	PartyUp_OnButton( item, UIE_GET_FOCUS, PartyUp_CouchFocused )
	if ( func == null )
		PartyUp_SwitchTexts( item )
	else
		PartyUp_OnButton( item, UIE_CLICK, func )
}

void function PartyUp_CouchFocused( var item )
{
	Hud_SetText( file.description, file.help[ item ] )
}

// `next`: "pilot" or "titan" goes on to those loadouts right away.
void function PartyUp_CouchOpen( int player, string next )
{
	CouchPlayer ornull found = PartyUp_CouchPlayer( player )
	if ( found == null || file.page > 0 )
		return
	CouchPlayer other = expect CouchPlayer( found )
	if ( other.stage != COUCH_IN_LOBBY )
	{
		PartyUp_CouchSay( Localize( "#PU_SPLIT_COMING", other.name ) )
		return
	}
	if ( !other.pad )
	{
		PartyUp_CouchSay( Localize( "#PU_SPLIT_UNPLUGGED", other.name ) )
		return
	}
	file.page = player
	file.code = other.code
	file.next = next
	file.given = false
	file.titled = null
	ClientCommand( "PartyUp_For " + other.code )

	// The page's switches change settings of their own, and those go to that player's copy.
	table said = PU_Split( "said " + player )
	file.settings = {}
	foreach ( string mine, string theirs in PartyUp_CouchSettings() )
	{
		string value = "set" in said && theirs in said.set ? expect string( said.set[ theirs ] ) : GetConVarString( theirs )
		SetConVarString( mine, value )
		file.settings[ mine ] <- value
	}
	EmitUISound( "Menu.Accept" )
	AdvanceMenu( file.menu )
}

void function PartyUp_CouchOpened()
{
	UI_SetPresentationType( ePresentationType.NO_MODELS )
	CouchPlayer ornull other = PartyUp_CouchPlayer( file.page )
	if ( other != null )
		Hud_SetUTF8Text( Hud_GetChild( file.menu, "Title" ), expect CouchPlayer( other ).name )
	PartyUp_CouchShow( false )
}

// Every frame. The page is gone when it isn't under any other anymore: Back, Esc, or the match started.
void function PartyUp_CouchPageThink()
{
	if ( file.page == 0 )
		return
	bool inLobby = !uiGlobal.isLoading && IsConnected() && IsFullyConnected() && PartyUp_InPrivateLobby()
	CouchPlayer ornull other = PartyUp_CouchPlayer( file.page )
	if ( inLobby && IsMenuInMenuStack( file.menu ) && ( other == null || !expect CouchPlayer( other ).pad ) )
	{
		// Nobody could leave it otherwise. That function only closes, so the lobby needs opening again, on its
		// first button: whoever's line was selected may be gone.
		CloseAllToTargetMenu( GetMenu( "PrivateLobbyMenu" ) )
		OpenMenuWrapper( uiGlobal.activeMenu, true )
	}
	if ( !IsMenuInMenuStack( file.menu ) )
	{
		PartyUp_CouchDone( inLobby )
		return
	}
	foreach ( string mine, string theirs in PartyUp_CouchSettings() )
	{
		string value = GetConVarString( mine )
		if ( value == file.settings[ mine ] )
			continue
		file.settings[ mine ] = value
		PU_Split( "do " + file.page + " set " + theirs + " " + value )
	}

	string answer = GetConVarString( "party_couch_for" ) // client/cl_partyup_couch.nut
	if ( !file.given && answer == file.code )
	{
		file.given = true
		if ( file.next != "" && uiGlobal.activeMenu == file.menu )
			PartyUp_CouchLoadouts( file.next )
		file.next = ""
	}
	PartyUp_CouchTitle()
}

void function PartyUp_CouchDone( bool inLobby )
{
	PartyUp_CouchShow( false )
	if ( inLobby )
		ClientCommand( "PartyUp_For 0" )
	SetConVarString( "party_couch_for", "" )
	Hud_SetText( Hud_GetChild( GetMenu( "EditPilotLoadoutsMenu" ), "MenuTitle" ), "#MENU_PILOT_LOADOUTS" )
	Hud_SetText( Hud_GetChild( GetMenu( "EditTitanLoadoutsMenu" ), "MenuTitle" ), "#MENU_TITAN_LOADOUTS" )
	file.page = 0
	file.code = ""
	file.next = ""
}

// The game's own loadout pages have whose they are in their title.
void function PartyUp_CouchTitle()
{
	var menu = uiGlobal.activeMenu
	if ( !file.shown || menu == file.titled )
		return
	file.titled = menu
	CouchPlayer ornull other = PartyUp_CouchPlayer( file.page )
	if ( other == null )
		return
	if ( menu == GetMenu( "EditPilotLoadoutsMenu" ) )
		Hud_SetText( Hud_GetChild( menu, "MenuTitle" ), "#PU_COUCH_PILOT_TITLE", expect CouchPlayer( other ).name )
	else if ( menu == GetMenu( "EditTitanLoadoutsMenu" ) )
		Hud_SetText( Hud_GetChild( menu, "MenuTitle" ), "#PU_COUCH_TITAN_TITLE", expect CouchPlayer( other ).name )
}

void function PartyUp_CouchPilot( var button )
{
	PartyUp_CouchLoadouts( "pilot" )
}

void function PartyUp_CouchTitan( var button )
{
	PartyUp_CouchLoadouts( "titan" )
}

// Only once the match knows whose they are, or the first change would be to your own.
void function PartyUp_CouchLoadouts( string kind )
{
	if ( !file.given )
	{
		file.next = kind
		return
	}
	if ( !PartyUp_CouchShow( true ) )
	{
		PartyUp_CouchSay( Localize( "#PU_COUCH_NOT_YET" ) )
		return
	}
	AdvanceMenu( GetMenu( kind == "pilot" ? "EditPilotLoadoutsMenu" : "EditTitanLoadoutsMenu" ) )
}

// Puts that player's loadouts into the menus, or yours again. The match's own data doesn't change.
bool function PartyUp_CouchShow( bool theirs )
{
	if ( theirs == file.shown )
		return true
	if ( !theirs )
	{
		file.shown = false
		PU_Split( "do " + file.page + " keep" )
		if ( !CanRunClientScript() || GetUIPlayer() == null )
			return true // the next map reads them again
		PartyUp_ShowLoadouts( 1 )
		RunClientScript( "PartyUp_ShowLoadouts", 1 )
		thread InitUISpawnLoadoutIndexes()
		return true
	}
	if ( !CanRunClientScript() || !PartyUp_ShowLoadouts( file.page ) )
		return false
	RunClientScript( "PartyUp_ShowLoadouts", file.page )
	int[2] used = PartyUp_ShownInUse( file.page )
	uiGlobal.pilotSpawnLoadoutIndex = used[ 0 ]
	uiGlobal.titanSpawnLoadoutIndex = used[ 1 ]
	file.shown = true
	return true
}

void function PartyUp_CouchTeam( var button )
{
	if ( GetGamemodeVarOrUseValue( PrivateMatch_GetSelectedMode(), "max_teams", "2" ) != "2" )
	{
		PartyUp_CouchSay( Localize( "#PU_UI_NO_TEAMS_TO_SWITCH" ) )
		return
	}
	EmitUISound( "Menu_GameSummary_ScreenSlideIn" )
	PU_Split( "do " + file.page + " switch" )
	CloseActiveMenu() // to the team list, where they see it
}

void function PartyUp_CouchLeave( var button )
{
	DialogData dialogData
	dialogData.header = Localize( "#PU_SPLIT_LEAVE_TITLE" )
	dialogData.message = Localize( "#PU_SPLIT_LEAVE_TEXT" )
	AddDialogButton( dialogData, Localize( "#PU_SPLIT_LEAVE" ), PartyUp_CouchLeaves )
	AddDialogButton( dialogData, "#CANCEL" )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	AddDialogFooter( dialogData, "#B_BUTTON_CANCEL" )
	OpenDialog( dialogData )
}

void function PartyUp_CouchLeaves()
{
	PU_Split( "do " + file.page + " leave" )
}
