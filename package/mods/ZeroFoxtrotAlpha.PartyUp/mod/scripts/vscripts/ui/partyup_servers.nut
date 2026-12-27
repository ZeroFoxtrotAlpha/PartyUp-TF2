untyped
// Servers for the party: Find a Server joins the busiest one everybody fits on, and the Servers
// page lists them all. Both use Northstar's own server list.

global function PartyUp_AddServersMenu
global function PartyUp_OpenServers
global function PartyUp_FindServer
global function PartyUp_MayPickServer

const float TRIED_FOR = 300.0 // Find a Server doesn't send you back to one it just tried

struct
{
	var menu
	var searchBox
	var countLabel
	array<var> buttons
	array<var> playerLabels
	array<var> mapLabels
	array<var> modeLabels
	array<ServerInfo> servers // what the list shows, busiest first
	int top = 0
	bool room = true
	bool hideEmpty = true
	bool loading = false
	bool finding = false
	bool wheelOn = false
	bool justOpened = false
	string search = ""
	table<string, float> tried
} file

void function PartyUp_AddServersMenu()
{
	PartyUp_AddMenu( "PartyUpServersMenu", $"resource/ui/menus/partyup_servers.menu", $"resource/ui/menus/partyup_servers_large.menu", PartyUp_InitServersMenu )
}

void function PartyUp_InitServersMenu()
{
	RegisterSignal( "PartyUpServersRefresh" )
	file.menu = GetMenu( "PartyUpServersMenu" )
	file.searchBox = Hud_GetChild( file.menu, "TxtSearch" )
	file.countLabel = Hud_GetChild( file.menu, "LblCount" )
	file.buttons = []
	file.playerLabels = []
	file.mapLabels = []
	file.modeLabels = []
	for ( int i = 0; i < PartyUp_CountRows( file.menu, "BtnServer" ); i++ )
	{
		var button = Hud_GetChild( file.menu, "BtnServer" + i )
		file.buttons.append( button )
		file.playerLabels.append( Hud_GetChild( file.menu, "LblPlayers" + i ) )
		file.mapLabels.append( Hud_GetChild( file.menu, "LblMap" + i ) )
		file.modeLabels.append( Hud_GetChild( file.menu, "LblMode" + i ) )
		array<var> labels = [ Hud_GetChild( file.menu, "LblServerName" + i ), file.playerLabels[ i ], file.mapLabels[ i ], file.modeLabels[ i ] ]
		PartyUp_AddRow( button, Hud_GetChild( file.menu, "RowServer" + i ), labels )
		PartyUp_OnButton( button, UIE_CLICK, PartyUp_ServerClicked )
		PartyUp_OnButton( button, UIE_GET_FOCUS, PartyUp_ServerFocused )
	}
	PartyUp_ListEnds( file.menu, "Servers", Hud_GetChild( file.menu, "BtnRoom" ), file.buttons, PartyUp_ServersScroll )
	PartyUp_OnButton( file.searchBox, UIE_CHANGE, PartyUp_ServersSearch )
	PartyUp_OnButton( Hud_GetChild( file.menu, "BtnRoom" ), UIE_CLICK, PartyUp_ServersRoom )
	PartyUp_OnButton( Hud_GetChild( file.menu, "BtnEmpty" ), UIE_CLICK, PartyUp_ServersEmpty )

	PartyUp_OnMenu( file.menu, eUIEvent.MENU_OPEN, PartyUp_ServersOpened )
	PartyUp_OnMenu( file.menu, eUIEvent.MENU_CLOSE, PartyUp_ServersClosed )
	PartyUp_Footer( file.menu, BUTTON_A, "#A_BUTTON_SELECT" )
	PartyUp_Footer( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
	PartyUp_Footer( file.menu, BUTTON_X, Localize( "#PU_X_BUTTON_REFRESH" ), Localize( "#PU_REFRESH" ), PartyUp_ServersRefresh )
	PartyUp_Footer( file.menu, BUTTON_Y, Localize( "#PU_SERVERS_Y_BUTTON_JOIN_THE_BUSIEST" ), Localize( "#PU_SERVERS_JOIN_THE_BUSIEST" ), PartyUp_ServersFind )
}

// Only the leader picks, and only when everyone's ready: the same rules as Server Browser.
bool function PartyUp_MayPickServer()
{
	if ( PartyUp_IsFollower() )
	{
		PartyUp_ShowLeaderOnly()
		return false
	}
	if ( PartyUp_WaitingForReady() )
	{
		PartyUp_ShowNotReady()
		return false
	}
	return true
}

int function PartyUp_PartySize()
{
	return maxint( expect int( PartyUp_GetStatus().peopleCount ), 1 )
}

// ---------------------------------------------------------------- Find a Server

void function PartyUp_FindServer( string filter )
{
	if ( PartyUp_MayPickServer() && !file.finding )
		thread PartyUp_FindServerThread( filter )
}

void function PartyUp_FindServerThread( string filter )
{
	file.finding = true
	OnThreadEnd( function() : ()
	{
		file.finding = false
	} )
	PU_LocalNotice( filter == "" ? Localize( "#PU_SERVERS_LOOKING_FOR_A_SERVER" ) : Localize( "#PU_SERVERS_LOOKING_FOR_A_SERVER_WITH", filter ) )
	if ( !PartyUp_RequestServers() )
	{
		PartyUp_ServersProblem( Localize( "#PU_THE_NORTHSTAR_SERVER_LIST_CANT" ) )
		return
	}

	int size = PartyUp_PartySize()
	array<ServerInfo> fits
	foreach ( ServerInfo server in PartyUp_ListServers( filter, true, true ) )
	{
		if ( server.id in file.tried && Time() - file.tried[ server.id ] < TRIED_FOR )
			continue
		if ( !server.requiresPassword && !PartyUp_SameServer( server.name, PartyUp_CurrentServer() ) )
			fits.append( server )
	}
	// One that everybody has the mods for, if there is any. Or else the busiest, and whoever
	// misses something gets Sync and Join.
	ServerInfo ornull pick = null
	foreach ( ServerInfo server in fits )
	{
		if ( PartyUp_MissingMods( server.requiredMods ).len() > 0 || PartyUp_PartyLacks( PartyUp_GetStatus(), server.requiredMods ).len() > 0 )
			continue
		pick = server
		break
	}
	if ( pick == null && fits.len() > 0 )
		pick = fits[ 0 ]
	if ( pick != null )
	{
		ServerInfo server = expect ServerInfo( pick )
		file.tried[ server.id ] <- Time()
		PU_LocalNotice( Localize( "#PU_SERVERS_FOUND", PartyUp_ShownServer( server.name ), server.playerCount, server.maxPlayerCount ) )
		PartyUp_JoinServer( server.name, server.id )
		return
	}
	file.tried.clear()
	if ( filter == "" )
		PartyUp_ServersProblem( size == 1 ? Localize( "#PU_SERVERS_NO_SERVER_HAS_PLAYERS_ON" ) : Localize( "#PU_SERVERS_NO_SERVER_HAS_PLAYERS_ON_IT_AND_ROOM_FOR", size ) )
	else
		PartyUp_ServersProblem( size == 1 ? Localize( "#PU_SERVERS_NO_SERVER_WITH_HAS_PLAYERS", filter ) : Localize( "#PU_SERVERS_NO_SERVER_WITH_HAS_PLAYERS_ON_IT_AND_ROO", filter, size ) )
}

void function PartyUp_ServersProblem( string text )
{
	if ( uiGlobal.activeMenu == null || IsDialog( uiGlobal.activeMenu ) )
	{
		PU_LocalNotice( text )
		return
	}
	DialogData dialogData
	dialogData.header = Localize( "#PU_SERVERS_NO_SERVER_FOUND" )
	dialogData.message = text
	AddDialogButton( dialogData, "#OK" )
	OpenDialog( dialogData )
}

// Servers that match, busiest first.
array<ServerInfo> function PartyUp_ListServers( string search, bool room, bool hideEmpty )
{
	int size = PartyUp_PartySize()
	string term = strip( search ).tolower()
	array<ServerInfo> list
	foreach ( ServerInfo server in NSGetGameServers() )
	{
		if ( hideEmpty && server.playerCount == 0 )
			continue
		if ( room && server.maxPlayerCount - server.playerCount < size )
			continue
		if ( term != "" && !PartyUp_ServerMatches( server, term ) )
			continue
		list.append( server )
	}
	list.sort( PartyUp_BusiestFirst )
	return list
}

int function PartyUp_BusiestFirst( ServerInfo a, ServerInfo b )
{
	if ( a.playerCount != b.playerCount )
		return a.playerCount > b.playerCount ? -1 : 1
	return 0
}

bool function PartyUp_ServerMatches( ServerInfo server, string term )
{
	array<string> texts = [ PartyUp_StripColors( server.name ), PartyUp_MapName( server.map ), PartyUp_ModeName( server.playlist ), server.playlist, server.region ]
	foreach ( text in texts )
	{
		if ( text.tolower().find( term ) != null )
			return true
	}
	return false
}

string function PartyUp_MapName( string map )
{
	return Localize( GetMapDisplayName( map ) )
}

string function PartyUp_ModeName( string playlist )
{
	return playlist == "" ? "" : Localize( GetGameModeDisplayName( playlist ) )
}

// ---------------------------------------------------------------- the Servers page

void function PartyUp_OpenServers( string search )
{
	if ( !PartyUp_MayPickServer() )
		return
	file.search = search
	PartyUp_OpenPage( "PartyUpServersMenu" )
}

void function PartyUp_ServersOpened()
{
	UI_SetPresentationType( ePresentationType.NO_MODELS )
	if ( file.wheelOn )
		return
	file.wheelOn = true
	RegisterButtonPressedCallback( MOUSE_WHEEL_UP, PartyUp_ServersUp )
	RegisterButtonPressedCallback( MOUSE_WHEEL_DOWN, PartyUp_ServersDown )
	Hud_SetText( file.searchBox, file.search )
	file.top = 0
	file.justOpened = true
	PartyUp_ServersShowDetails( -1 )
	PartyUp_ServersRefresh( null )
}

void function PartyUp_ServersClosed()
{
	Signal( uiGlobal.signalDummy, "PartyUpServersRefresh" )
	if ( !file.wheelOn )
		return
	file.wheelOn = false
	DeregisterButtonPressedCallback( MOUSE_WHEEL_UP, PartyUp_ServersUp )
	DeregisterButtonPressedCallback( MOUSE_WHEEL_DOWN, PartyUp_ServersDown )
}

void function PartyUp_ServersRefresh( var button )
{
	thread PartyUp_ServersLoad()
}

void function PartyUp_ServersLoad()
{
	Signal( uiGlobal.signalDummy, "PartyUpServersRefresh" )
	EndSignal( uiGlobal.signalDummy, "PartyUpServersRefresh" )
	file.loading = true
	PartyUp_ServersRender()
	bool listed = PartyUp_RequestServers()
	file.loading = false
	PartyUp_ServersFilter()
	if ( file.justOpened && file.servers.len() > 0 )
		PartyUp_StartInList( file.menu, file.searchBox, file.buttons[ 0 ] )
	file.justOpened = false
	if ( !listed )
		Hud_SetText( file.countLabel, Localize( "#PU_SERVERS_THE_NORTHSTAR_SERVER_LIST_CANT" ) )
}

void function PartyUp_ServersFilter()
{
	file.servers = PartyUp_ListServers( Hud_GetUTF8Text( file.searchBox ), file.room, file.hideEmpty )
	file.top = minint( file.top, maxint( file.servers.len() - file.buttons.len(), 0 ) )
	PartyUp_ServersRender()
}

void function PartyUp_ServersRender()
{
	int size = PartyUp_PartySize()
	PartyUp_ButtonText( Hud_GetChild( file.menu, "BtnRoom" ), size == 1 ? Localize( "#PU_SERVERS_HIDE_FULL", PartyUp_OnOff( file.room ) ) : Localize( "#PU_SERVERS_ROOM_FOR", size, PartyUp_OnOff( file.room ) ) )
	PartyUp_ButtonText( Hud_GetChild( file.menu, "BtnEmpty" ), Localize( "#PU_SERVERS_HIDE_EMPTY", PartyUp_OnOff( file.hideEmpty ) ) )

	for ( int i = 0; i < file.buttons.len(); i++ )
	{
		int index = file.top + i
		bool used = !file.loading && index < file.servers.len()
		if ( !used )
		{
			PartyUp_ShowRow( file.buttons[ i ], false )
			continue
		}
		ServerInfo server = file.servers[ index ]
		PartyUp_ShowRow( file.buttons[ i ], true, PartyUp_ServerName( server, 46 ) + ( server.requiresPassword ? "  " + Localize( "#PU_SERVERS_PASSWORD" ) : "" ) )
		Hud_SetText( file.playerLabels[ i ], server.playerCount + "/" + server.maxPlayerCount )
		Hud_SetText( file.mapLabels[ i ], PartyUp_MapName( server.map ) )
		Hud_SetText( file.modeLabels[ i ], PartyUp_ModeName( server.playlist ) )
	}

	string count = Localize( "#PU_SERVERS_ASKING_NORTHSTAR_WHOS_ONLINE" )
	if ( !file.loading )
	{
		int total = file.servers.len()
		if ( total == 0 )
			count = Localize( "#PU_SERVERS_NO_SERVERS_MATCH_TRY_ANOTHER" )
		else if ( total <= file.buttons.len() )
			count = total == 1 ? Localize( "#PU_SERVERS_1_SERVER" ) : Localize( "#PU_SERVERS_SERVERS_2", total )
		else
			count = Localize( "#PU_SERVERS_OF_SERVERS", ( file.top + 1 ), ( file.top + file.buttons.len() ), total, PartyUp_MoreWord() )
	}
	Hud_SetText( file.countLabel, count )
	PartyUp_ListArrows( file.menu, !file.loading && file.servers.len() > file.buttons.len() )
	PartyUp_DrawRows()
}

// Without colors or line breaks, short enough for its column, and never read as a "#TEXT" the game
// would try to translate.
string function PartyUp_ServerName( ServerInfo server, int most )
{
	string name = StringReplace( PartyUp_ShownServer( server.name ), "\n", " ", true )
	name = PartyUp_Cut( name, most )
	return name.find( "#" ) == 0 ? " " + name : name
}

void function PartyUp_ServersSearch( var box )
{
	file.top = 0
	if ( !file.loading )
		PartyUp_ServersFilter()
}

void function PartyUp_ServersRoom( var button )
{
	file.room = !file.room
	PartyUp_ServersFilter()
}

void function PartyUp_ServersEmpty( var button )
{
	file.hideEmpty = !file.hideEmpty
	PartyUp_ServersFilter()
}

void function PartyUp_ServersUp( var button )
{
	PartyUp_ServersScroll( -3 )
}

void function PartyUp_ServersDown( var button )
{
	PartyUp_ServersScroll( 3 )
}

// False if that was the end of the list.
bool function PartyUp_ServersScroll( int by )
{
	int last = maxint( file.servers.len() - file.buttons.len(), 0 )
	int top = minint( maxint( file.top + by, 0 ), last )
	if ( top == file.top || file.loading )
		return false
	file.top = top
	PartyUp_ServersRender()
	var focused = GetFocus()
	foreach ( i, button in file.buttons )
	{
		if ( button == focused )
			PartyUp_ServersShowDetails( file.top + i )
	}
	return true
}

void function PartyUp_ServerFocused( var button )
{
	PartyUp_ServersShowDetails( file.top + int( Hud_GetScriptID( button ) ) )
}

void function PartyUp_ServersShowDetails( int index )
{
	bool any = index >= 0 && index < file.servers.len()
	var image = Hud_GetChild( file.menu, "MapImage" )
	Hud_SetVisible( image, any )
	if ( !any )
	{
		Hud_SetText( Hud_GetChild( file.menu, "LblMap" ), "" )
		Hud_SetText( Hud_GetChild( file.menu, "LblMode" ), "" )
		Hud_SetText( Hud_GetChild( file.menu, "LblName" ), Localize( "#PU_SERVERS_PICK_A_SERVER_AND_THE" ) )
		Hud_SetText( Hud_GetChild( file.menu, "LblDetails" ), "" )
		return
	}
	ServerInfo server = file.servers[ index ]
	RuiSetImage( Hud_GetRui( image ), "basicImage", GetMapImageForMapName( server.map ) )
	Hud_SetText( Hud_GetChild( file.menu, "LblMap" ), PartyUp_MapName( server.map ) )
	Hud_SetText( Hud_GetChild( file.menu, "LblMode" ), PartyUp_ModeName( server.playlist ) )
	Hud_SetText( Hud_GetChild( file.menu, "LblName" ), PartyUp_ServerName( server, 90 ) )

	int open = server.maxPlayerCount - server.playerCount
	string details = open == 1 ? Localize( "#PU_SERVERS_PLAYING_1_OPEN_SLOT", server.playerCount ) : Localize( "#PU_SERVERS_PLAYING_OPEN_SLOTS", server.playerCount, open )
	if ( server.region != "" )
		details += "\n" + server.region
	array<RequiredModInfo> missing = PartyUp_MissingMods( server.requiredMods )
	array<string> lacks = PartyUp_PartyLacks( PartyUp_GetStatus(), server.requiredMods )
	if ( missing.len() > 0 )
		details += "\n\n" + Localize( "#PU_SERVERS_YOU_NEED", PartyUp_ModNames( missing ) )
	if ( lacks.len() > 0 )
		details += ( missing.len() > 0 ? "\n" : "\n\n" ) + PartyUp_JoinList( lacks, ".\n" ) + "."
	if ( missing.len() + lacks.len() > 0 )
		details += "\n" + Localize( "#PU_SERVERS_SYNC_AND_JOIN_GETS_THEM" )
	if ( server.requiresPassword )
		details += "\n\n" + Localize( "#PU_SERVERS_HAS_A_PASSWORD_JOIN_IT" )
	Hud_SetText( Hud_GetChild( file.menu, "LblDetails" ), details )
}

void function PartyUp_ServerClicked( var button )
{
	int index = file.top + int( Hud_GetScriptID( button ) )
	if ( index >= file.servers.len() || !PartyUp_MayPickServer() )
		return
	ServerInfo server = file.servers[ index ]
	PartyUp_JoinServer( server.name, server.id )
}

void function PartyUp_ServersFind( var button )
{
	PartyUp_FindServer( strip( Hud_GetUTF8Text( file.searchBox ) ) )
}
