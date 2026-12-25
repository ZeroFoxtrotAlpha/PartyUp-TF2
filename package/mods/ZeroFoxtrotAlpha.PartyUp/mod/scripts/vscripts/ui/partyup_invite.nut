untyped
// Invite Friends: your Steam friends with a search box, whoever can play right now first. Click one
// and they get a Steam invite. A party starts with the first invite.

global function PartyUp_AddInviteMenu

const int INVITE_ROWS = 14
const float FRIENDS_TIMEOUT = 10.0

struct
{
	var menu
	var searchBox
	var showButton
	var countLabel
	var description
	array<var> buttons
	array<var> labels
	array<table> friends // everyone, whoever can play right now first
	array<table> shown   // after the search and the filter
	int top = 0
	bool recentOnly = false // only people you've partied with lately, newest first
	string status = ""      // instead of the count: loading, or what went wrong
	bool wheelOn = false
	bool justOpened = false
} file

void function PartyUp_AddInviteMenu()
{
	AddMenu( "PartyUpInviteMenu", $"resource/ui/menus/partyup_invite.menu", PartyUp_InitInviteMenu )
}

void function PartyUp_InitInviteMenu()
{
	RegisterSignal( "PartyUpInviteClosed" )

	file.menu = GetMenu( "PartyUpInviteMenu" )
	file.searchBox = Hud_GetChild( file.menu, "TxtSearch" )
	file.showButton = Hud_GetChild( file.menu, "BtnShow" )
	file.countLabel = Hud_GetChild( file.menu, "LblCount" )
	file.description = Hud_GetChild( file.menu, "Description" )
	for ( int i = 0; i < INVITE_ROWS; i++ )
	{
		var button = Hud_GetChild( file.menu, "BtnFriend" + i )
		file.buttons.append( button )
		file.labels.append( Hud_GetChild( file.menu, "LblFriend" + i ) )
		array<var> labels = [ Hud_GetChild( file.menu, "LblFriendName" + i ), file.labels[ i ] ]
		PartyUp_AddRow( button, Hud_GetChild( file.menu, "RowFriend" + i ), labels )
		AddButtonEventHandler( button, UIE_CLICK, PartyUp_FriendClicked )
	}
	AddButtonEventHandler( file.searchBox, UIE_CHANGE, PartyUp_InviteSearch )
	AddButtonEventHandler( file.showButton, UIE_CLICK, PartyUp_InviteShow )

	AddMenuEventHandler( file.menu, eUIEvent.MENU_OPEN, PartyUp_InviteOpened )
	AddMenuEventHandler( file.menu, eUIEvent.MENU_CLOSE, PartyUp_InviteClosed )
	AddMenuFooterOption( file.menu, BUTTON_A, "#A_BUTTON_SELECT" )
	AddMenuFooterOption( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
	AddMenuFooterOption( file.menu, BUTTON_X, "%[X_BUTTON|]% Refresh", "Refresh", PartyUp_InviteRefresh )
	AddMenuFooterOption( file.menu, BUTTON_Y, "%[Y_BUTTON|]% Invite Your Last Party", "Invite Your Last Party", PartyUp_InviteLastParty )
}

void function PartyUp_InviteOpened()
{
	UI_SetPresentationType( ePresentationType.NO_MODELS )
	if ( file.wheelOn )
		return
	file.wheelOn = true
	RegisterButtonPressedCallback( MOUSE_WHEEL_UP, PartyUp_InviteUp )
	RegisterButtonPressedCallback( MOUSE_WHEEL_DOWN, PartyUp_InviteDown )
	Hud_SetText( file.searchBox, "" )
	file.recentOnly = false
	file.justOpened = true
	PartyUp_InviteHelp( "Click a friend to invite them. They get it in Steam, and in the game if they're in the lobby.\n\nFriends in Titanfall 2 and people you've played with lately are at the top." )
	PartyUp_InviteRefresh( null )
}

void function PartyUp_InviteClosed()
{
	Signal( uiGlobal.signalDummy, "PartyUpInviteClosed" )
	if ( !file.wheelOn )
		return
	file.wheelOn = false
	DeregisterButtonPressedCallback( MOUSE_WHEEL_UP, PartyUp_InviteUp )
	DeregisterButtonPressedCallback( MOUSE_WHEEL_DOWN, PartyUp_InviteDown )
}

void function PartyUp_InviteHelp( string text )
{
	Hud_SetText( file.description, text )
}

// ---------------------------------------------------------------- the list

void function PartyUp_InviteRefresh( var button )
{
	thread PartyUp_InviteLoad()
}

void function PartyUp_InviteLoad()
{
	Signal( uiGlobal.signalDummy, "PartyUpInviteClosed" )
	EndSignal( uiGlobal.signalDummy, "PartyUpInviteClosed" )

	file.friends = []
	file.top = 0
	file.status = "Loading your Steam friends..."
	PartyUp_InviteFilter()
	if ( !PU_RequestFriends() )
	{
		file.status = "Steam isn't connected yet. Refresh in a moment."
		PartyUp_InviteFilter()
		return
	}

	float giveUp = Time() + FRIENDS_TIMEOUT
	while ( Time() < giveUp )
	{
		string json = PU_GetFriends()
		if ( json != "" )
		{
			// Already in order.
			table data = DecodeJSON( json )
			if ( "friends" in data )
			{
				foreach ( f in expect array( data.friends ) )
					file.friends.append( expect table( f ) )
			}
			file.status = ""
			PartyUp_InviteFilter()
			if ( file.justOpened && file.shown.len() > 0 )
				PartyUp_StartInList( file.menu, file.searchBox, file.buttons[ 0 ] )
			file.justOpened = false
			return
		}
		wait 0.1
	}
	file.status = "Steam didn't send your friends list. Refresh to try again."
	PartyUp_InviteFilter()
}

string function PartyUp_FriendState( table f )
{
	if ( f.inParty )
		return "In Your Party"
	if ( "invited" in f )
		return "Invited"
	if ( f.tf2 )
		return "In Titanfall 2"
	if ( !f.friend )
		return "Not a Steam Friend"
	var state = f.state
	if ( state == 0 )
		return "Offline"
	if ( state == 2 )
		return "Busy"
	if ( state == 3 || state == 4 )
		return "Away"
	return f.game ? "In Another Game" : "Online"
}

void function PartyUp_InviteFilter()
{
	string term = strip( Hud_GetUTF8Text( file.searchBox ) ).tolower()
	file.shown = []
	foreach ( f in file.friends )
	{
		// Recent players who aren't Steam friends only show under Recent Players.
		if ( file.recentOnly ? !f.recent : !f.friend )
			continue
		if ( term == "" || expect string( f.name ).tolower().find( term ) != null )
			file.shown.append( f )
	}
	if ( file.recentOnly )
		file.shown = PartyUp_SortByRecent( file.shown )
	file.top = minint( file.top, maxint( file.shown.len() - INVITE_ROWS, 0 ) )
	PartyUp_InviteRender()
}

// Newest first: the order you last partied with them.
array<table> function PartyUp_SortByRecent( array<table> list )
{
	array<table> sorted
	foreach ( f in list )
	{
		var rf = f.recentRank
		int at = sorted.len()
		for ( int i = 0; i < sorted.len(); i++ )
		{
			if ( rf < sorted[ i ].recentRank )
			{
				at = i
				break
			}
		}
		sorted.insert( at, f )
	}
	return sorted
}

void function PartyUp_InviteRender()
{
	Hud_SetText( file.showButton, file.recentOnly ? "Show: Recent Players" : "Show: Friends" )
	for ( int i = 0; i < INVITE_ROWS; i++ )
	{
		int index = file.top + i
		bool used = index < file.shown.len()
		if ( !used )
		{
			PartyUp_ShowRow( file.buttons[ i ], false )
			continue
		}
		PartyUp_ShowRow( file.buttons[ i ], true, PartyUp_InviteName( expect string( file.shown[ index ].name ) ) )
		Hud_SetText( file.labels[ i ], PartyUp_FriendState( file.shown[ index ] ) )
	}

	int total = file.shown.len()
	string count = file.status
	if ( count == "" )
	{
		if ( total == 0 )
			count = file.recentOnly ? "Nobody here yet. People you party with show up here." : "No friends match."
		else if ( total <= INVITE_ROWS )
			count = total + ( total == 1 ? " friend" : " friends" )
		else
			count = ( file.top + 1 ) + "-" + ( file.top + INVITE_ROWS ) + " of " + total + ". Scroll for more."
	}
	Hud_SetText( file.countLabel, count )
	PartyUp_DrawRows()
}

// Streamer Mode: only the first letter (the search still finds the full name).
string function PartyUp_InviteName( string name )
{
	if ( !GetConVarBool( "party_streamer" ) || name.len() == 0 )
		return name
	// A whole letter, however many bytes it takes.
	int end = 1
	while ( end < name.len() )
	{
		var c = name[ end ]
		if ( ( expect int( c ) & 0xC0 ) != 0x80 )
			break
		end++
	}
	return name.slice( 0, end ) + "*****"
}

// ---------------------------------------------------------------- input

void function PartyUp_InviteSearch( var box )
{
	file.top = 0
	PartyUp_InviteFilter()
}

void function PartyUp_InviteShow( var button )
{
	file.recentOnly = !file.recentOnly
	file.top = 0
	PartyUp_InviteFilter()
}

void function PartyUp_InviteUp( var button )
{
	PartyUp_InviteScroll( -3 )
}

void function PartyUp_InviteDown( var button )
{
	PartyUp_InviteScroll( 3 )
}

void function PartyUp_InviteScroll( int by )
{
	int top = minint( maxint( file.top + by, 0 ), maxint( file.shown.len() - INVITE_ROWS, 0 ) )
	if ( top == file.top )
		return
	file.top = top
	PartyUp_InviteRender()
}

void function PartyUp_InviteLastParty( var button )
{
	if ( PU_Command( "INVITERECENT" ) )
		PartyUp_InviteHelp( "Inviting everyone from your last party." )
	else
		PartyUp_InviteHelp( "Steam isn't connected yet. Try again in a moment." )
}

void function PartyUp_FriendClicked( var button )
{
	int index = file.top + int( Hud_GetScriptID( button ) )
	if ( index >= file.shown.len() )
		return
	table f = file.shown[ index ]
	string name = PartyUp_InviteName( expect string( f.name ) )
	if ( f.inParty )
	{
		PartyUp_InviteHelp( name + " is already in your party." )
	}
	else if ( PU_InviteUser( expect string( f.id ) ) )
	{
		EmitUISound( "UI_Networks_Invitation_Accepted" )
		if ( !( "invited" in f ) )
			f.invited <- true
		PartyUp_InviteHelp( "Invite sent to " + name + "." )
	}
	else
	{
		PartyUp_InviteHelp( "Couldn't invite " + name + ": Steam isn't connected." )
	}
	PartyUp_InviteRender()
}
