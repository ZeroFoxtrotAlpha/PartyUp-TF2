untyped
// Invite Friends: your Steam friends with a search box, whoever can play right now first. Click one
// and they get a Steam invite. A party starts with the first invite.

global function PartyUp_AddInviteMenu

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
	PartyUp_AddMenu( "PartyUpInviteMenu", $"resource/ui/menus/partyup_invite.menu", $"resource/ui/menus/partyup_invite_large.menu", PartyUp_InitInviteMenu )
}

void function PartyUp_InitInviteMenu()
{
	RegisterSignal( "PartyUpInviteClosed" )

	file.menu = GetMenu( "PartyUpInviteMenu" )
	file.searchBox = Hud_GetChild( file.menu, "TxtSearch" )
	file.showButton = Hud_GetChild( file.menu, "BtnShow" )
	file.countLabel = Hud_GetChild( file.menu, "LblCount" )
	file.description = Hud_GetChild( file.menu, "Description" )
	file.buttons = []
	file.labels = []
	for ( int i = 0; i < PartyUp_CountRows( file.menu, "BtnFriend" ); i++ )
	{
		var button = Hud_GetChild( file.menu, "BtnFriend" + i )
		file.buttons.append( button )
		file.labels.append( Hud_GetChild( file.menu, "LblFriend" + i ) )
		array<var> labels = [ Hud_GetChild( file.menu, "LblFriendName" + i ), file.labels[ i ] ]
		PartyUp_AddRow( button, Hud_GetChild( file.menu, "RowFriend" + i ), labels )
		PartyUp_OnButton( button, UIE_CLICK, PartyUp_FriendClicked )
	}
	PartyUp_ListEnds( file.menu, "Friends", file.showButton, file.buttons, PartyUp_InviteScroll )
	PartyUp_OnButton( file.searchBox, UIE_CHANGE, PartyUp_InviteSearch )
	PartyUp_OnButton( file.showButton, UIE_CLICK, PartyUp_InviteShow )

	PartyUp_OnMenu( file.menu, eUIEvent.MENU_OPEN, PartyUp_InviteOpened )
	PartyUp_OnMenu( file.menu, eUIEvent.MENU_CLOSE, PartyUp_InviteClosed )
	PartyUp_Footer( file.menu, BUTTON_A, "#A_BUTTON_SELECT" )
	PartyUp_Footer( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
	PartyUp_Footer( file.menu, BUTTON_X, Localize( "#PU_X_BUTTON_REFRESH" ), Localize( "#PU_REFRESH" ), PartyUp_InviteRefresh )
	PartyUp_Footer( file.menu, BUTTON_Y, Localize( "#PU_INVITE_Y_BUTTON_INVITE_YOUR_LAST" ), Localize( "#PU_INVITE_YOUR_LAST_PARTY" ), PartyUp_InviteLastParty )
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
	PartyUp_InviteHelp( Localize( "#PU_INVITE_PICK_A_FRIEND_TO_INVITE" ) )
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
	file.status = Localize( "#PU_INVITE_LOADING_YOUR_STEAM_FRIENDS" )
	PartyUp_InviteFilter()
	if ( !PU_RequestFriends() )
	{
		file.status = Localize( "#PU_INVITE_STEAM_ISNT_CONNECTED_YET_REFRESH" )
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
	file.status = Localize( "#PU_INVITE_STEAM_DIDNT_SEND_YOUR_FRIENDS" )
	PartyUp_InviteFilter()
}

string function PartyUp_FriendState( table f )
{
	if ( f.inParty )
		return Localize( "#PU_IN_YOUR_PARTY" )
	if ( "invited" in f )
		return Localize( "#PU_INVITE_INVITED" )
	if ( f.tf2 )
		return Localize( "#PU_INVITE_IN_TITANFALL_2" )
	if ( !f.friend )
		return Localize( "#PU_INVITE_NOT_A_STEAM_FRIEND" )
	var state = f.state
	if ( state == 0 )
		return Localize( "#PU_INVITE_OFFLINE" )
	if ( state == 2 )
		return Localize( "#PU_INVITE_BUSY" )
	if ( state == 3 || state == 4 )
		return Localize( "#PU_INVITE_AWAY" )
	return f.game ? Localize( "#PU_INVITE_IN_ANOTHER_GAME" ) : Localize( "#PU_INVITE_ONLINE" )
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
	file.top = minint( file.top, maxint( file.shown.len() - file.buttons.len(), 0 ) )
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
	PartyUp_ButtonText( file.showButton, file.recentOnly ? Localize( "#PU_INVITE_SHOW_RECENT_PLAYERS" ) : Localize( "#PU_INVITE_SHOW_FRIENDS" ) )
	for ( int i = 0; i < file.buttons.len(); i++ )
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
			count = file.recentOnly ? Localize( "#PU_INVITE_NOBODY_HERE_YET_PEOPLE_YOU" ) : Localize( "#PU_INVITE_NO_FRIENDS_MATCH" )
		else if ( total <= file.buttons.len() )
			count = total == 1 ? Localize( "#PU_INVITE_1_FRIEND" ) : Localize( "#PU_INVITE_FRIENDS_3", total )
		else
			count = Localize( "#PU_INVITE_OF", ( file.top + 1 ), ( file.top + file.buttons.len() ), total, PartyUp_MoreWord() )
	}
	Hud_SetText( file.countLabel, count )
	PartyUp_ListArrows( file.menu, total > file.buttons.len() )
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

// False if that was the end of the list.
bool function PartyUp_InviteScroll( int by )
{
	int top = minint( maxint( file.top + by, 0 ), maxint( file.shown.len() - file.buttons.len(), 0 ) )
	if ( top == file.top )
		return false
	file.top = top
	PartyUp_InviteRender()
	return true
}

void function PartyUp_InviteLastParty( var button )
{
	if ( PU_Command( "INVITERECENT" ) )
		PartyUp_InviteHelp( Localize( "#PU_INVITE_INVITING_EVERYONE_FROM_YOUR_LAST" ) )
	else
		PartyUp_InviteHelp( Localize( "#PU_STEAM_ISNT_CONNECTED_YET_TRY" ) )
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
		PartyUp_InviteHelp( Localize( "#PU_INVITE_IS_ALREADY_IN_YOUR_PARTY", name ) )
	}
	else if ( PU_InviteUser( expect string( f.id ) ) )
	{
		EmitUISound( "UI_Networks_Invitation_Accepted" )
		if ( !( "invited" in f ) )
			f.invited <- true
		PartyUp_InviteHelp( Localize( "#PU_INVITE_INVITE_SENT_TO", name ) )
	}
	else
	{
		PartyUp_InviteHelp( Localize( "#PU_INVITE_COULDNT_INVITE_STEAM_ISNT_CONNECTED", name ) )
	}
	PartyUp_InviteRender()
}
