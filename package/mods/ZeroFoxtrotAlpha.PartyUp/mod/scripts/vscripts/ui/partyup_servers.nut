untyped
// Servers for the party: Find a Server joins the busiest one everybody fits on, and the Servers
// page lists them all. Both use Northstar's own server list.

global function PartyUp_AddServersMenu
global function PartyUp_OpenServers
global function PartyUp_FindServer
global function PartyUp_MayPickServer

const int SERVER_ROWS = 14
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
	AddMenu( "PartyUpServersMenu", $"resource/ui/menus/partyup_servers.menu", PartyUp_InitServersMenu )
}

void function PartyUp_InitServersMenu()
{
	RegisterSignal( "PartyUpServersRefresh" )
	file.menu = GetMenu( "PartyUpServersMenu" )
	file.searchBox = Hud_GetChild( file.menu, "TxtSearch" )
	file.countLabel = Hud_GetChild( file.menu, "LblCount" )
	for ( int i = 0; i < SERVER_ROWS; i++ )
	{
		var button = Hud_GetChild( file.menu, "BtnServer" + i )
		file.buttons.append( button )
		file.playerLabels.append( Hud_GetChild( file.menu, "LblPlayers" + i ) )
		file.mapLabels.append( Hud_GetChild( file.menu, "LblMap" + i ) )
		file.modeLabels.append( Hud_GetChild( file.menu, "LblMode" + i ) )
		array<var> labels = [ file.playerLabels[ i ], file.mapLabels[ i ], file.modeLabels[ i ] ]
		PartyUp_AddRow( button, labels )
		AddButtonEventHandler( button, UIE_CLICK, PartyUp_ServerClicked )
		AddButtonEventHandler( button, UIE_GET_FOCUS, PartyUp_ServerFocused )
	}
	AddButtonEventHandler( file.searchBox, UIE_CHANGE, PartyUp_ServersSearch )
	AddButtonEventHandler( Hud_GetChild( file.menu, "BtnRoom" ), UIE_CLICK, PartyUp_ServersRoom )
	AddButtonEventHandler( Hud_GetChild( file.menu, "BtnEmpty" ), UIE_CLICK, PartyUp_ServersEmpty )

	AddMenuEventHandler( file.menu, eUIEvent.MENU_OPEN, PartyUp_ServersOpened )
	AddMenuEventHandler( file.menu, eUIEvent.MENU_CLOSE, PartyUp_ServersClosed )
	AddMenuFooterOption( file.menu, BUTTON_A, "#A_BUTTON_SELECT" )
	AddMenuFooterOption( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
	AddMenuFooterOption( file.menu, BUTTON_X, "%[X_BUTTON|]% Refresh", "Refresh", PartyUp_ServersRefresh )
	AddMenuFooterOption( file.menu, BUTTON_Y, "%[Y_BUTTON|]% Join the Busiest", "Join the Busiest", PartyUp_ServersFind )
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
	return maxint( expect array( PartyUp_GetStatus().members ).len(), 1 )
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
	PU_LocalNotice( filter == "" ? "Looking for a server..." : "Looking for a server with \"" + filter + "\"..." )
	if ( !PartyUp_RequestServers() )
	{
		PartyUp_ServersProblem( "The Northstar server list can't be reached right now." )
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
		PU_LocalNotice( "Found " + PartyUp_ShownServer( server.name ) + " (" + server.playerCount + "/" + server.maxPlayerCount + ")." )
		PartyUp_JoinServer( server.name, server.id )
		return
	}
	file.tried.clear()
	PartyUp_ServersProblem( ( filter == "" ? "No server" : "No server with \"" + filter + "\"" ) + " has players on it and " + ( size == 1 ? "an open slot" : "room for " + size ) + " right now." )
}

void function PartyUp_ServersProblem( string text )
{
	if ( uiGlobal.activeMenu == null || IsDialog( uiGlobal.activeMenu ) )
	{
		PU_LocalNotice( text )
		return
	}
	DialogData dialogData
	dialogData.header = "NO SERVER FOUND"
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
		Hud_SetText( file.countLabel, "The Northstar server list can't be reached right now. Refresh to try again." )
}

void function PartyUp_ServersFilter()
{
	file.servers = PartyUp_ListServers( Hud_GetUTF8Text( file.searchBox ), file.room, file.hideEmpty )
	file.top = minint( file.top, maxint( file.servers.len() - SERVER_ROWS, 0 ) )
	PartyUp_ServersRender()
}

void function PartyUp_ServersRender()
{
	int size = PartyUp_PartySize()
	Hud_SetText( Hud_GetChild( file.menu, "BtnRoom" ), size == 1 ? "Hide Full: " + PartyUp_OnOff( file.room ) : "Room for " + size + ": " + PartyUp_OnOff( file.room ) )
	Hud_SetText( Hud_GetChild( file.menu, "BtnEmpty" ), "Hide Empty: " + PartyUp_OnOff( file.hideEmpty ) )

	for ( int i = 0; i < SERVER_ROWS; i++ )
	{
		int index = file.top + i
		bool used = !file.loading && index < file.servers.len()
		Hud_SetVisible( file.buttons[ i ], used )
		Hud_SetEnabled( file.buttons[ i ], used )
		Hud_SetVisible( file.playerLabels[ i ], used )
		Hud_SetVisible( file.mapLabels[ i ], used )
		Hud_SetVisible( file.modeLabels[ i ], used )
		if ( !used )
			continue
		ServerInfo server = file.servers[ index ]
		Hud_SetText( file.buttons[ i ], PartyUp_ServerName( server, 46 ) + ( server.requiresPassword ? "  [Password]" : "" ) )
		Hud_SetText( file.playerLabels[ i ], server.playerCount + "/" + server.maxPlayerCount )
		Hud_SetText( file.mapLabels[ i ], PartyUp_MapName( server.map ) )
		Hud_SetText( file.modeLabels[ i ], PartyUp_ModeName( server.playlist ) )
	}

	string count = "Loading servers..."
	if ( !file.loading )
	{
		int total = file.servers.len()
		if ( total == 0 )
			count = "No servers match. Try another search, or turn a filter off."
		else if ( total <= SERVER_ROWS )
			count = total + ( total == 1 ? " server" : " servers" )
		else
			count = ( file.top + 1 ) + "-" + ( file.top + SERVER_ROWS ) + " of " + total + " servers. Scroll for more."
	}
	Hud_SetText( file.countLabel, count )
	PartyUp_DrawRows()
}

string function PartyUp_OnOff( bool on )
{
	return on ? "On" : "Off"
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

void function PartyUp_ServersScroll( int by )
{
	int last = maxint( file.servers.len() - SERVER_ROWS, 0 )
	int top = minint( maxint( file.top + by, 0 ), last )
	if ( top == file.top || file.loading )
		return
	file.top = top
	PartyUp_ServersRender()
	var focused = GetFocus()
	foreach ( i, button in file.buttons )
	{
		if ( button == focused )
			PartyUp_ServersShowDetails( file.top + i )
	}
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
		Hud_SetText( Hud_GetChild( file.menu, "LblName" ), "Pick a server and the party goes there." )
		Hud_SetText( Hud_GetChild( file.menu, "LblDetails" ), "" )
		return
	}
	ServerInfo server = file.servers[ index ]
	RuiSetImage( Hud_GetRui( image ), "basicImage", GetMapImageForMapName( server.map ) )
	Hud_SetText( Hud_GetChild( file.menu, "LblMap" ), PartyUp_MapName( server.map ) )
	Hud_SetText( Hud_GetChild( file.menu, "LblMode" ), PartyUp_ModeName( server.playlist ) )
	Hud_SetText( Hud_GetChild( file.menu, "LblName" ), PartyUp_ServerName( server, 90 ) )

	int open = server.maxPlayerCount - server.playerCount
	string details = server.playerCount + " playing, " + open + ( open == 1 ? " open slot" : " open slots" )
	if ( server.region != "" )
		details += "\n" + server.region
	array<RequiredModInfo> missing = PartyUp_MissingMods( server.requiredMods )
	array<string> lacks = PartyUp_PartyLacks( PartyUp_GetStatus(), server.requiredMods )
	if ( missing.len() > 0 )
		details += "\n\nYou need " + PartyUp_ModNames( missing ) + "."
	if ( lacks.len() > 0 )
		details += ( missing.len() > 0 ? "\n" : "\n\n" ) + PartyUp_JoinList( lacks, ".\n" ) + "."
	if ( missing.len() + lacks.len() > 0 )
		details += "\nSync and Join gets them on the way."
	if ( server.requiresPassword )
		details += "\n\nHas a password. Join it from the server browser or the PartyUp Manager."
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
