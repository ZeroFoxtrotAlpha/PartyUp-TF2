untyped
// Split screen, in player one's game: says where you are, lets the others into your match, gives your
// own picture its new size, and has the Split Screen page. Who joins and who leaves is worked out in
// the plugin (plugin/src/split). What everybody does in the lobby is in partyup_couch.nut, and the hidden
// copies' side in partyup_seat.nut.

global function PartyUp_AddSplitMenu
global function PartyUp_MenusBack
global function PartyUp_PictureSize
global function PartyUp_SplitInit
global function PartyUp_SplitOn
global function PartyUp_SplitLetIn
global function PartyUp_SplitName
global function PartyUp_SplitProblem
global function PartyUp_SplitNoRoom
global function PartyUp_SplitWay
global function PartyUp_SplitNotTested

const float SPLIT_TICK = 0.1
const float SPLIT_IDLE = 0.5
const float SPLIT_MENUS_OUT = 0.2
const float SPLIT_LIST = 0.3
const float SPLIT_OUT = 1.0
const int SPLIT_MOST = 4
const int SPLIT_PARTY_MOST = 8

struct
{
	var menu
	var description
	table<var, string> help
	string said = "" // what came of the last button, until you're at another one

	string place = "away"
	string way = "none" // whose match it is: "here" yours, "friend" the party leader's
	bool browser = false // Northstar's server browser is open
	float listAt = 0.0 // when it was last waiting for its list
	bool on = false       // somebody else plays here, or is on their way
	bool ready = false    // the match lets them in
	string look = ""
	float toldAt = -99.0
	float menusOutSince = -1.0
	float outSince = -1.0 // no connection, and no map on its way
} file

void function PartyUp_SplitInit()
{
	if ( !PU_Complete() )
		return
	PartyUp_CouchInit()
	thread PartyUp_SplitThink()
}

// ---------------------------------------------------------------- for the other scripts

// Your match has to let the others in: they don't sign in, because they play with your copy of the game.
bool function PartyUp_SplitOn()
{
	return file.on && file.way == "here"
}

// On Linux it's there like on Windows, but it hasn't run on a real one yet.
string function PartyUp_SplitNotTested()
{
	return PU_Proton() ? "\n\n" + Localize( "#PU_SPLIT_NOT_TESTED" ) : ""
}

string function PartyUp_SplitWay()
{
	return file.way
}

// Why nobody else can sit down here, or "". Friends online and everybody next to them count.
string function PartyUp_SplitNoRoom()
{
	table st = PartyUp_GetStatus()
	return st.inParty && st.peopleCount >= SPLIT_PARTY_MOST ? Localize( "#PU_SPLIT_PARTY_FULL" ) : ""
}

// The server settings for that are in place.
void function PartyUp_SplitLetIn( bool ready )
{
	file.ready = ready
}

// What this player is called. Everybody on this screen has a name of their own, or the team list couldn't
// tell them apart.
string function PartyUp_SplitName( int player )
{
	string name = strip( StringReplace( GetConVarString( "party_split_name" + player ), "|", "", true ) )
	if ( name == "" )
		return PartyUp_SplitDefaultName( player )
	bool taken = name == GetPlayerName()
	for ( int i = 2; i < player && !taken; i++ )
		taken = name == PartyUp_SplitName( i )
	return taken ? name + " " + player : name
}

// With friends online, "Player 2" could be on any couch.
string function PartyUp_SplitDefaultName( int player )
{
	if ( expect array( PartyUp_GetStatus().members ).len() > 1 )
		return GetPlayerName() + " (" + player + ")"
	return Localize( "#PU_SPLIT_PLAYER", player )
}

// ---------------------------------------------------------------- think loop

// "menus": the lobby, where everybody shares your menu. "level": where everybody has their own part of
// the screen. What's played there doesn't matter here. Also finds out whose match it is.
string function PartyUp_SplitPlace()
{
	if ( !GetConVarBool( "party_split" ) || !PU_CanSplit() )
		return "away"
	// On the way from one map to the next you're nowhere for a moment.
	if ( uiGlobal.isLoading || ( IsConnected() && !IsFullyConnected() ) )
		return file.place
	table st = PartyUp_GetStatus()
	bool friends = expect array( st.members ).len() > 1
	file.way = "none"
	if ( PartyUp_InOwnMatch() )
		file.way = "here"
	else if ( PartyUp_InRemoteGame() && friends && !st.leader && PartyUp_LeaderHosts( st ) && st.hostSeats )
		file.way = "friend"
	else if ( friends && !PartyUp_InRemoteGame() )
		return file.on ? "menus" : "away" // the couch stays together until the party goes on
	else
		return "away"
	return PartyUp_InPrivateLobby() ? "menus" : "level"
}

void function PartyUp_SplitThink()
{
	for ( ;; )
	{
		if ( file.place == "away" )
			wait SPLIT_IDLE
		else if ( file.place == "menus" && file.on )
			WaitFrame() // everybody's buttons go through here
		else
			wait SPLIT_TICK
		PartyUp_MenusBack()
		PartyUp_CouchFrame()
		PartyUp_SplitBrowser()
		if ( fabs( Time() - file.toldAt ) < SPLIT_TICK )
			continue
		file.toldAt = Time()

		string place = PartyUp_SplitPlace()
		if ( place == "away" && file.place == "away" && !file.on )
			continue
		if ( place != file.place )
			file.look = "" // the plugin may have started over
		file.place = place
		if ( !PartyUp_SplitTell() )
			return
	}
}

// Northstar's own server browser: said before you pick a server there.
void function PartyUp_SplitBrowser()
{
	bool browser = "ServerBrowserMenu" in uiGlobal.menus && uiGlobal.activeMenu == GetMenu( "ServerBrowserMenu" )
	// When the list comes in, Northstar puts the highlight on the first server, also under an open box. Then
	// neither A nor Escape would close it.
	if ( browser && !file.browser )
	{
		if ( NSIsRequestingServerList() )
			file.listAt = Time()
		if ( fabs( Time() - file.listAt ) < SPLIT_LIST )
			return
	}
	if ( browser && !file.browser && file.on )
	{
		DialogData dialogData
		dialogData.header = Localize( "#PU_SPLIT_SPLIT_SCREEN" )
		dialogData.message = Localize( "#PU_SPLIT_PUBLIC", PartyUp_CouchNames() )
		AddDialogButton( dialogData, "#OK" )
		OpenDialog( dialogData )
	}
	if ( browser || uiGlobal.activeMenu == null || !IsDialog( uiGlobal.activeMenu ) )
		file.browser = browser
}

string function PartyUp_SplitLayout()
{
	switch ( GetConVarInt( "party_split_layout" ) )
	{
		case 1:
			return "top"
		case 2:
			return "side"
	}
	return "auto"
}

// A map is loading, or about to. In the main menu without a match, nothing is.
bool function PartyUp_SplitLoading()
{
	if ( IsConnected() || uiGlobal.isLoading )
	{
		file.outSince = -1.0
		return uiGlobal.isLoading || !IsFullyConnected()
	}
	if ( file.outSince < 0.0 || Time() < file.outSince )
		file.outSince = Time()
	return Time() - file.outSince < SPLIT_OUT
}

string function PartyUp_YesNo( bool yes )
{
	return yes ? " 1" : " 0"
}

// Tells the plugin where you are, and does what it answers. False: there's no plugin, or an older one.
bool function PartyUp_SplitTell()
{
	string look = PartyUp_SplitLayout() + " " + PartyUp_SplitName( 2 ) + "|" + PartyUp_SplitName( 3 ) + "|" + PartyUp_SplitName( 4 )
	bool loading = PartyUp_SplitLoading()
	bool open = file.place == "menus" && file.way != "none" && !loading && PartyUp_SplitNoRoom() == ""
	bool ready = file.ready || file.way == "friend"
	bool settled = ( uiGlobal.mapSupportsMenuModelsUpdated || !IsConnected() ) && ( file.place != "menus" || uiGlobal.activeMenu != null )
	table now = PU_Split( "at " + file.place + PartyUp_YesNo( loading ) + PartyUp_YesNo( ready ) + PartyUp_YesNo( IsControllerModeActive() ) + PartyUp_YesNo( open ) + PartyUp_YesNo( settled ) + " " + file.way + " " + GetConVarString( "platform_user_id" ) )
	if ( "wait" in now )
		return true // it's just starting somebody's copy
	if ( !( "news" in now ) )
		return false
	if ( look != file.look && PU_Split( "look " + look ).ok == true )
		file.look = look

	file.on = now.busy == true
	// The window stays the way it is. Only what your game draws gets another size, and PartyUp puts it in
	// its place.
	string size = expect string( now.set )
	if ( size != "" )
		PartyUp_PictureSize( size )
	PartyUp_CouchTell( now, open )
	return true
}

// "1280 720 1": the size of the picture, and that it's in a window. In a narrow part of the screen, the
// game would put black bars around it. PartyUp makes the menus fit instead.
void function PartyUp_PictureSize( string size )
{
	string bars = expect string( PU_Split( "shape " + size.slice( 0, size.len() - 2 ) + " " + GetConVarString( "mat_letterbox_aspect_threshold" ) ).bars )
	if ( bars != "" )
		SetConVarString( "mat_letterbox_aspect_threshold", bars )
	ClientCommand( "mat_setvideomode " + size )
}

// A new picture size starts the menus over. In a lobby they then wait for a word that the game only says
// once, when the map loads, and never open.
void function PartyUp_MenusBack()
{
	if ( uiGlobal.mapSupportsMenuModelsUpdated || uiGlobal.isLoading || !IsConnected() || !IsFullyConnected() )
		file.menusOutSince = -1.0
	else if ( file.menusOutSince < 0.0 )
		file.menusOutSince = Time()
	else if ( Time() - file.menusOutSince >= SPLIT_MENUS_OUT )
	{
		bool said = false
		if ( CanRunClientScript() )
		{
			// While a map is on its way out, it can look as if its scripts were still there.
			try
			{
				RunClientScript( "PartyUp_CouchMenuModels" )
				said = true
			}
			catch ( e )
			{
			}
		}
		if ( !said )
			UpdateUIMapSupportsMenuModels( IsLobby() )
	}
}

void function PartyUp_SplitProblem( string problem )
{
	if ( file.place != "menus" || uiGlobal.activeMenu == null || IsDialog( uiGlobal.activeMenu ) )
	{
		PU_LocalNotice( problem )
		return
	}
	DialogData dialogData
	dialogData.header = Localize( "#PU_SPLIT_NO_MORE_PLAYERS" )
	dialogData.message = problem
	AddDialogButton( dialogData, "#OK" )
	OpenDialog( dialogData )
}

// ---------------------------------------------------------------- the page

void function PartyUp_AddSplitMenu()
{
	PartyUp_AddMenu( "PartyUpSplitMenu", $"resource/ui/menus/partyup_split.menu", $"resource/ui/menus/partyup_split_large.menu", PartyUp_InitSplitMenu )
}

void function PartyUp_InitSplitMenu()
{
	file.menu = GetMenu( "PartyUpSplitMenu" )
	file.description = Hud_GetChild( file.menu, "Description" )
	PartyUp_SplitSetting( "SwchSplit", Localize( "#PU_SPLIT_SPLIT_SCREEN" ), Localize( "#PU_SPLIT_SWITCH_HELP" ) )
	PartyUp_SplitSetting( "SwchLayout", Localize( "#PU_SPLIT_LAYOUT" ), Localize( "#PU_SPLIT_LAYOUT_HELP" ) )
	PartyUp_SplitSetting( "SwchShare", Localize( "#PU_SPLIT_SHARE" ), Localize( "#PU_SPLIT_SHARE_HELP" ) )
	for ( int i = 2; i <= SPLIT_MOST; i++ )
	{
		var box = Hud_GetChild( file.menu, "TxtName" + i )
		Hud_SetText( Hud_GetChild( file.menu, "LblName" + i ), Localize( "#PU_SPLIT_PLAYER", i ) )
		file.help[ box ] <- Localize( "#PU_SPLIT_NAMES_HELP" )
		PartyUp_OnButton( box, UIE_GET_FOCUS, PartyUp_SplitFocused )
	}
	PartyUp_SplitSetting( "BtnForget", Localize( "#PU_SPLIT_FORGET" ), Localize( "#PU_SPLIT_FORGET_HELP" ) )
	PartyUp_OnButton( Hud_GetChild( file.menu, "BtnForget" ), UIE_CLICK, PartyUp_SplitForget )
	PartyUp_OnMenu( file.menu, eUIEvent.MENU_OPEN, PartyUp_SplitOpened )
	PartyUp_OnMenu( file.menu, eUIEvent.MENU_CLOSE, PartyUp_SplitClosed )
	PartyUp_Footer( file.menu, BUTTON_A, "#A_BUTTON_SELECT" )
	PartyUp_Footer( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
}

void function PartyUp_SplitSetting( string name, string label, string help )
{
	var button = Hud_GetChild( file.menu, name )
	PartyUp_WideText( button, label )
	PartyUp_SwitchTexts( button )
	file.help[ button ] <- help
	PartyUp_OnButton( button, UIE_GET_FOCUS, PartyUp_SplitFocused )
}

void function PartyUp_SplitFocused( var item )
{
	if ( Hud_GetHudName( item ) != "BtnForget" )
		file.said = ""
	// The Large Layout has less room for it.
	string text = file.said == "" ? file.help[ item ] : file.said
	Hud_SetText( file.description, PartyUp_LayoutIsLarge() ? StringReplace( text, "\n\n", "\n", true ) : text )
}

void function PartyUp_SplitOpened()
{
	UI_SetPresentationType( ePresentationType.NO_MODELS )
	file.said = ""
	table pc = PU_Split( "" )
	int most = expect int( pc.most )
	string room = most < SPLIT_MOST ? PartyUp_CouchNoRoom( most, expect string( pc.short ) ) : Localize( "#PU_SPLIT_THIS_PC", most )
	Hud_SetText( Hud_GetChild( file.menu, "LblHow" ), Localize( "#PU_SPLIT_HOW", room ) + PartyUp_SplitNotTested() )
	for ( int i = 2; i <= SPLIT_MOST; i++ )
		Hud_SetText( Hud_GetChild( file.menu, "TxtName" + i ), PartyUp_SplitName( i ) )
}

void function PartyUp_SplitClosed()
{
	for ( int i = 2; i <= SPLIT_MOST; i++ )
	{
		string name = strip( Hud_GetUTF8Text( Hud_GetChild( file.menu, "TxtName" + i ) ) )
		SetConVarString( "party_split_name" + i, name == PartyUp_SplitDefaultName( i ) ? "" : name )
	}
	SavePlayerSettings()
}

// Everybody besides you starts over.
void function PartyUp_SplitForget( var button )
{
	DialogData dialogData
	dialogData.header = Localize( "#PU_SPLIT_FORGET_TITLE" )
	dialogData.message = Localize( "#PU_SPLIT_FORGET_TEXT" )
	AddDialogButton( dialogData, Localize( "#PU_SPLIT_FORGET_YES" ), PartyUp_SplitForgets )
	AddDialogButton( dialogData, "#CANCEL" )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	AddDialogFooter( dialogData, "#B_BUTTON_CANCEL" )
	OpenDialog( dialogData )
}

void function PartyUp_SplitForgets()
{
	if ( PU_Split( "forget" ).ok != true )
	{
		PartyUp_SplitSays( "#PU_SPLIT_FORGET_LATER" )
		return
	}
	for ( int i = 2; i <= SPLIT_MOST; i++ )
	{
		SetConVarString( "party_split_name" + i, "" )
		Hud_SetText( Hud_GetChild( file.menu, "TxtName" + i ), PartyUp_SplitName( i ) )
	}
	SavePlayerSettings()
	PartyUp_SplitSays( "#PU_SPLIT_FORGOTTEN" )
}

void function PartyUp_SplitSays( string text )
{
	file.said = Localize( text )
	Hud_SetText( file.description, file.said )
}
