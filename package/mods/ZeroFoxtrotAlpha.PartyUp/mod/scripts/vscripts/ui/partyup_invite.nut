untyped
// PartyUp invite menu: your Steam friends list with a search box. Click a friend to send a
// Steam party invite (a party is created first if you're not in one).

global function PartyUp_AddInviteMenu
global function PartyUp_OpenInviteMenu

const int INVITE_ROWS = 10
const float FRIENDS_TIMEOUT = 10.0

struct
{
	var menu
	var searchBox
	var pageLabel
	var statusLabel
	array<var> buttons
	array<table> friends // everyone, sorted
	array<table> shown   // after the search filter
	int page = 0
	string status = ""
	bool recentOnly = false // Recent: only people you've partied with lately, newest first
} file

void function PartyUp_AddInviteMenu()
{
	AddMenu( "PartyUpInviteMenu", $"resource/ui/menus/partyup_invite.menu", PartyUp_InitInviteMenu )
}

void function PartyUp_InitInviteMenu()
{
	RegisterSignal( "PartyUpInviteClosed" )

	file.menu = GetMenu( "PartyUpInviteMenu" )
	file.searchBox = Hud_GetChild( file.menu, "SearchBox" )
	file.pageLabel = Hud_GetChild( file.menu, "BtnPageLabel" )
	file.statusLabel = Hud_GetChild( file.menu, "BtnStatus" )

	for ( int i = 0; i < INVITE_ROWS; i++ )
	{
		var button = Hud_GetChild( file.menu, "BtnFriend" + i )
		file.buttons.append( button )
		AddButtonEventHandler( button, UIE_CLICK, PartyUp_OnFriendClicked )
	}

	AddButtonEventHandler( file.searchBox, UIE_CHANGE, PartyUp_OnSearchChanged )
	AddButtonEventHandler( Hud_GetChild( file.menu, "BtnRecent" ), UIE_CLICK, PartyUp_OnRecentToggle )
	AddButtonEventHandler( Hud_GetChild( file.menu, "BtnInviteRecent" ), UIE_CLICK, PartyUp_OnInviteRecent )
	AddButtonEventHandler( Hud_GetChild( file.menu, "BtnPrevPage" ), UIE_CLICK, PartyUp_OnPrevPage )
	AddButtonEventHandler( Hud_GetChild( file.menu, "BtnNextPage" ), UIE_CLICK, PartyUp_OnNextPage )

	AddMenuEventHandler( file.menu, eUIEvent.MENU_OPEN, PartyUp_OnInviteMenuOpened )
	AddMenuEventHandler( file.menu, eUIEvent.MENU_CLOSE, PartyUp_OnInviteMenuClosed )

	AddMenuFooterOption( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
	AddMenuFooterOption( file.menu, BUTTON_Y, "%[Y_BUTTON|]% Refresh", "Refresh", PartyUp_OnRefresh )
}

void function PartyUp_OpenInviteMenu()
{
	if ( file.menu == null )
		return
	if ( GetActiveMenu() == file.menu )
		return
	AdvanceMenu( file.menu )
}

void function PartyUp_OnInviteMenuOpened()
{
	Hud_SetText( Hud_GetChild( file.menu, "Title" ), "INVITE FRIENDS" )
	Hud_SetText( file.searchBox, "" )
	file.page = 0
	file.recentOnly = false
	Hud_SetText( Hud_GetChild( file.menu, "BtnRecent" ), "Recent: Off" )
	PartyUp_LoadFriends()
	Hud_SetFocused( file.searchBox )
}

void function PartyUp_OnInviteMenuClosed()
{
	Signal( uiGlobal.signalDummy, "PartyUpInviteClosed" )
}

void function PartyUp_OnRefresh( var button )
{
	PartyUp_LoadFriends()
}

void function PartyUp_LoadFriends()
{
	Signal( uiGlobal.signalDummy, "PartyUpInviteClosed" )
	file.friends = []
	file.shown = []
	if ( !PU_RequestFriends() )
	{
		PartyUp_SetInviteStatus( "Steam isn't connected yet. Try again in a moment." )
		PartyUp_RenderFriends()
		return
	}
	PartyUp_SetInviteStatus( "Loading your Steam friends..." )
	PartyUp_RenderFriends()
	thread PartyUp_WaitForFriends()
}

void function PartyUp_WaitForFriends()
{
	EndSignal( uiGlobal.signalDummy, "PartyUpInviteClosed" )

	float giveUp = Time() + FRIENDS_TIMEOUT
	while ( Time() < giveUp )
	{
		string json = PU_GetFriends()
		if ( json != "" )
		{
			table data = DecodeJSON( json )
			array<table> list
			if ( "friends" in data )
			{
				foreach ( f in data.friends )
					list.append( expect table( f ) )
			}
			file.friends = PartyUp_SortFriends( list )
			PartyUp_SetInviteStatus( list.len() == 0 ? "No Steam friends found." : "Click a friend to invite them to your party." )
			PartyUp_ApplySearch()
			return
		}
		wait 0.1
	}

	PartyUp_SetInviteStatus( "Couldn't get your friends list from Steam. Press Refresh to try again." )
}

// Titanfall 2 players first, then online, away, offline; A to Z within each.
int function PartyUp_FriendRank( table f )
{
	if ( f.inParty )
		return 5
	// People you've partied with recently, if they're online
	if ( "recent" in f && f.recent && f.state != 0 )
		return 0
	if ( f.tf2 )
		return 0
	// JSON numbers can't be cast with int() here, so compare them as they are.
	var state = f.state
	if ( state == 1 || state == 5 || state == 6 )
		return f.game ? 2 : 1
	if ( state == 0 )
		return 4
	return 3
}

// Plain insertion sort: the game's built-in array sort fails on these tables.
array<table> function PartyUp_SortFriends( array<table> list )
{
	array<table> sorted
	foreach ( f in list )
	{
		int at = sorted.len()
		for ( int i = 0; i < sorted.len(); i++ )
		{
			if ( PartyUp_CompareFriends( f, sorted[ i ] ) < 0 )
			{
				at = i
				break
			}
		}
		sorted.insert( at, f )
	}
	return sorted
}

int function PartyUp_CompareFriends( table a, table b )
{
	int ra = PartyUp_FriendRank( a )
	int rb = PartyUp_FriendRank( b )
	if ( ra != rb )
		return ra < rb ? -1 : 1
	string na = expect string( a.name ).tolower()
	string nb = expect string( b.name ).tolower()
	if ( na == nb )
		return 0
	return na < nb ? -1 : 1
}

string function PartyUp_FriendStatusText( table f )
{
	if ( "invited" in f )
		return "Invite sent"
	if ( f.inParty )
		return "In your party"
	string recent = ( "recent" in f && f.recent ) ? " (played together recently)" : ""
	if ( "friend" in f && f.friend == false )
		return "Not on your friends list (played together recently)"
	if ( f.tf2 )
		return "Playing Titanfall 2" + recent
	var state = f.state
	if ( state == 0 )
		return "Offline" + recent
	if ( state == 2 )
		return "Busy" + recent
	if ( state == 3 )
		return "Away" + recent
	if ( state == 4 )
		return "Snooze" + recent
	return ( f.game ? "In another game" : "Online" ) + recent
}

void function PartyUp_OnSearchChanged( var box )
{
	file.page = 0
	PartyUp_ApplySearch()
}

void function PartyUp_ApplySearch()
{
	string search = strip( Hud_GetUTF8Text( file.searchBox ) ).tolower()
	file.shown = []
	foreach ( f in file.friends )
	{
		bool isFriend = !( "friend" in f ) || f.friend == true
		bool isRecent = "recent" in f && f.recent == true
		// Recent players who aren't Steam friends only show under Recent.
		if ( file.recentOnly ? !isRecent : !isFriend )
			continue
		if ( search == "" || expect string( f.name ).tolower().find( search ) != null )
			file.shown.append( f )
	}
	if ( file.recentOnly )
		file.shown = PartyUp_SortByRecent( file.shown )
	int pages = PartyUp_PageCount()
	if ( file.page >= pages )
		file.page = pages - 1
	PartyUp_RenderFriends()
}

int function PartyUp_PageCount()
{
	int pages = ( file.shown.len() + INVITE_ROWS - 1 ) / INVITE_ROWS
	return pages < 1 ? 1 : pages
}

void function PartyUp_RenderFriends()
{
	for ( int i = 0; i < INVITE_ROWS; i++ )
	{
		var button = file.buttons[ i ]
		int index = file.page * INVITE_ROWS + i
		if ( index < file.shown.len() )
		{
			table f = file.shown[ index ]
			Hud_SetText( button, PartyUp_ShownName( expect string( f.name ) ) + "   -   " + PartyUp_FriendStatusText( f ) )
			Hud_Show( button )
		}
		else
		{
			Hud_SetText( button, "" )
			Hud_Hide( button )
		}
	}

	string pageText = "Page " + ( file.page + 1 ) + " of " + PartyUp_PageCount()
	if ( file.recentOnly )
		pageText += "   (" + file.shown.len() + " recent)"
	else if ( file.friends.len() > 0 )
		pageText += "   (" + file.shown.len() + " of " + PartyUp_FriendCount() + " friends)"
	Hud_SetText( file.pageLabel, pageText )
	Hud_SetText( file.statusLabel, file.status )
}

int function PartyUp_FriendCount()
{
	int n = 0
	foreach ( f in file.friends )
	{
		if ( !( "friend" in f ) || f.friend == true )
			n++
	}
	return n
}

// Newest first: the order you last partied with them.
array<table> function PartyUp_SortByRecent( array<table> list )
{
	array<table> sorted
	foreach ( f in list )
	{
		var rf = "recentRank" in f ? f.recentRank : 999
		int at = sorted.len()
		for ( int i = 0; i < sorted.len(); i++ )
		{
			var rs = "recentRank" in sorted[ i ] ? sorted[ i ].recentRank : 999
			if ( rf < rs )
			{
				at = i
				break
			}
		}
		sorted.insert( at, f )
	}
	return sorted
}

void function PartyUp_OnRecentToggle( var button )
{
	file.recentOnly = !file.recentOnly
	Hud_SetText( button, file.recentOnly ? "Recent: On" : "Recent: Off" )
	file.page = 0
	PartyUp_ApplySearch()
	if ( file.friends.len() > 0 )
	{
		if ( file.recentOnly )
			PartyUp_SetInviteStatus( file.shown.len() == 0 ? "No recent players yet. Party up with someone first." : "People you've partied with lately, newest first. Click one to invite them." )
		else
			PartyUp_SetInviteStatus( "Click a friend to invite them to your party." )
	}
}

void function PartyUp_OnInviteRecent( var button )
{
	if ( !PU_InviteCommand( "INVITERECENT", "" ) )
	{
		PartyUp_SetInviteStatus( "Steam isn't connected yet. Try again in a moment." )
		return
	}
	PartyUp_SetInviteStatus( "Inviting your last party..." )
}

// Streamer mode: show only the first letter (search still matches full names).
string function PartyUp_ShownName( string name )
{
	if ( !GetConVarBool( "party_streamer" ) || name.len() == 0 )
		return name
	return name.slice( 0, 1 ) + "*****"
}

void function PartyUp_SetInviteStatus( string text )
{
	file.status = text
	if ( file.statusLabel != null )
		Hud_SetText( file.statusLabel, text )
}

void function PartyUp_OnPrevPage( var button )
{
	if ( file.page > 0 )
	{
		file.page--
		PartyUp_RenderFriends()
	}
}

void function PartyUp_OnNextPage( var button )
{
	if ( file.page < PartyUp_PageCount() - 1 )
	{
		file.page++
		PartyUp_RenderFriends()
	}
}

void function PartyUp_OnFriendClicked( var button )
{
	int index = file.page * INVITE_ROWS + int( Hud_GetScriptID( button ) )
	if ( index >= file.shown.len() )
		return

	table f = file.shown[ index ]
	string name = expect string( f.name )
	if ( f.inParty )
	{
		PartyUp_SetInviteStatus( PartyUp_ShownName( name ) + " is already in your party." )
		return
	}

	if ( PU_InviteUser( expect string( f.id ) ) )
	{
		if ( !( "invited" in f ) )
			f.invited <- true
		PartyUp_SetInviteStatus( "Invite sent to " + PartyUp_ShownName( name ) + ". They'll get it in Steam." )
	}
	else
	{
		PartyUp_SetInviteStatus( "Couldn't invite " + PartyUp_ShownName( name ) + ": Steam isn't connected." )
	}
	PartyUp_RenderFriends()
}

// ---------------------------------------------------------------- plugin bridge
bool function PU_RequestFriends()
{
	#if PARTYUP
		return PartyUp_RequestFriends()
	#else
		return false
	#endif
}

string function PU_GetFriends()
{
	#if PARTYUP
		return PartyUp_GetFriends()
	#else
		return ""
	#endif
}

bool function PU_InviteUser( string steamId )
{
	#if PARTYUP
		return PartyUp_InviteUser( steamId )
	#else
		return false
	#endif
}

bool function PU_InviteCommand( string name, string arg )
{
	#if PARTYUP
		return PartyUp_Command( name, arg )
	#else
		return false
	#endif
}
