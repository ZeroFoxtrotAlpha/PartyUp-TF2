untyped
// Lists whose rows have more than one text: who plays, which map, "In Use". The game's own buttons
// cover texts behind them when they light up, and texts in front of them catch the mouse. So a row
// is the game's row graphic, its texts, and a see-through button over them.
//
// The Large Layout's buttons are made the same way, because the game puts a button's text at its top,
// however tall it is. PartyUp_ButtonText and the ones after it work with either kind.

global function PartyUp_AddRow
global function PartyUp_ShowRow
global function PartyUp_DrawRows
global function PartyUp_ButtonText
global function PartyUp_WideText
global function PartyUp_ShowButton
global function PartyUp_ChooseButton
global function PartyUp_SwitchTexts
global function PartyUp_DrawSwitches
global function PartyUp_StartInList
global function PartyUp_ListEnds
global function PartyUp_ListArrows

struct ListRow
{
	var button
	var graphic
	array<var> labels // the name first
	bool lit = false
	bool chosen = false // the one of a list that's shown next to it
}

// A switch of the Large Layout, with a text for each thing it can be on.
struct SwitchTexts
{
	var button
	array<var> texts
	int shown = -1
	bool lit = false
}

// A list that scrolls, for the D-pad and the arrow keys: what's above it, and how to move it. The
// Large Layout has two buttons next to it, because a touch screen has no wheel.
struct ListEnds
{
	var top
	var bottom
	var up
	var down
	var above
	array<var> buttons
	bool functionref( int ) scroll
}

struct
{
	table<var, ListRow> rows
	array<SwitchTexts> switches
	array<ListEnds> lists
} file

void function PartyUp_AddRow( var button, var graphic, array<var> labels )
{
	if ( button in file.rows )
		return // the page is back in this size
	ListRow row
	row.button = button
	row.graphic = graphic
	row.labels = labels
	file.rows[ button ] <- row
	AddButtonEventHandler( button, UIE_GET_FOCUS, PartyUp_RowLit )
	AddButtonEventHandler( button, UIE_LOSE_FOCUS, PartyUp_RowUnlit )
}

void function PartyUp_ShowRow( var button, bool used, string text = "" )
{
	Hud_SetVisible( button, used )
	Hud_SetEnabled( button, used )
	ListRow row = file.rows[ button ]
	Hud_SetVisible( row.graphic, used )
	foreach ( label in row.labels )
		Hud_SetVisible( label, used )
	if ( used )
		Hud_SetText( row.labels[ 0 ], text )
}

// True if this button is one of the Large Layout's: BtnSend has RowSend and TextSend under it, SwchMode
// has RowMode and TextMode, and so on. What a slider is on is next to it, in LblGain for SldGain.
bool function PartyUp_IsRow( var button )
{
	if ( button in file.rows )
		return true
	if ( !PartyUp_LayoutIsLarge() )
		return false
	string name = Hud_GetHudName( button )
	bool slider = name == "BtnDropButton"
	if ( slider )
		name = Hud_GetHudName( Hud_GetParent( button ) )
	name = name.slice( name.find( "Swch" ) == 0 ? 4 : 3 )
	var menu = GetParentMenu( button )
	if ( !Hud_HasChild( menu, "Text" + name ) )
		return false
	array<var> labels = [ Hud_GetChild( menu, "Text" + name ) ]
	if ( slider )
		labels.append( Hud_GetChild( menu, "Lbl" + name ) )
	PartyUp_AddRow( button, Hud_GetChild( menu, "Row" + name ), labels )
	return true
}

// For the game's wide buttons, switches and sliders, which draw their name themselves.
void function PartyUp_WideText( var button, string text )
{
	if ( PartyUp_IsRow( button ) )
		Hud_SetText( file.rows[ button ].labels[ 0 ], text )
	else
		SetButtonRuiText( button, text )
}

void function PartyUp_ButtonText( var button, string text )
{
	Hud_SetText( button, text )
	if ( PartyUp_IsRow( button ) )
		Hud_SetText( file.rows[ button ].labels[ 0 ], text )
}

void function PartyUp_ShowButton( var button, bool used, string text = "" )
{
	if ( used && text != "" )
		PartyUp_ButtonText( button, text )
	Hud_SetVisible( button, used )
	Hud_SetEnabled( button, used )
	if ( !PartyUp_IsRow( button ) )
		return
	Hud_SetVisible( file.rows[ button ].graphic, used )
	Hud_SetVisible( file.rows[ button ].labels[ 0 ], used )
}

void function PartyUp_ChooseButton( var button, bool chosen )
{
	if ( !PartyUp_IsRow( button ) )
	{
		Hud_SetSelected( button, chosen )
		return
	}
	file.rows[ button ].chosen = chosen
	PartyUp_RowDraw( button, file.rows[ button ].lit )
}

void function PartyUp_RowLit( var button )
{
	PartyUp_RowDraw( button, true )
}

void function PartyUp_RowUnlit( var button )
{
	PartyUp_RowDraw( button, false )
}

void function PartyUp_RowDraw( var button, bool lit )
{
	ListRow row = file.rows[ button ]
	row.lit = lit
	RuiSetBool( Hud_GetRui( row.graphic ), "isFocused", lit )
	foreach ( label in row.labels )
		PartyUp_RowColor( label, lit, row.chosen )
}

void function PartyUp_RowColor( var label, bool lit, bool chosen = false )
{
	int light = lit ? 24 : 220
	if ( chosen && !lit )
		Hud_SetColor( label, 254, 184, 0, 255 )
	else
		Hud_SetColor( label, light, light, light, 255 )
}

// A page opened or its list changed: a row can lose the highlight without a word about it.
void function PartyUp_DrawRows()
{
	var focused = GetFocus()
	foreach ( button, row in file.rows )
	{
		bool lit = button == focused
		if ( lit != row.lit )
			PartyUp_RowDraw( button, lit )
	}
}

// ---------------------------------------------------------------- the Large Layout's switches

// SwchMode has ValMode0, ValMode1 and so on over it, in the order of its list.
void function PartyUp_SwitchTexts( var button )
{
	var menu = GetParentMenu( button )
	string name = Hud_GetHudName( button )
	if ( !PartyUp_PageIsNew() || !PartyUp_LayoutIsLarge() || name.slice( 0, 4 ) != "Swch" )
		return
	SwitchTexts texts
	texts.button = button
	for ( int i = 0; i < PartyUp_CountRows( menu, "Val" + name.slice( 4 ) ); i++ )
		texts.texts.append( Hud_GetChild( menu, "Val" + name.slice( 4 ) + i ) )
	file.switches.append( texts )
}

// A switch changes by a click, by left and right, and when something else changes its setting.
void function PartyUp_DrawSwitches( var menu )
{
	var focused = GetFocus()
	foreach ( pick in file.switches )
	{
		if ( GetParentMenu( pick.button ) != menu )
			continue
		int shown = Hud_IsVisible( pick.button ) ? Hud_GetDialogListSelectionIndex( pick.button ) : -1
		bool lit = pick.button == focused
		if ( shown == pick.shown && lit == pick.lit )
			continue
		pick.shown = shown
		pick.lit = lit
		foreach ( i, text in pick.texts )
		{
			Hud_SetVisible( text, i == shown )
			PartyUp_RowColor( text, lit )
		}
	}
}

// Going up from the first row or down from the last one lands on a spot nobody sees (tools/pages.py).
// The list moves on by one and you stay on that row, until there's nothing more to show. "tag" is what
// those two spots are called in the menu file, so it's never a text to translate.
void function PartyUp_ListEnds( var menu, string tag, var above, array<var> buttons, bool functionref( int ) scroll )
{
	if ( !PartyUp_PageIsNew() )
		return
	ListEnds list
	list.top = Hud_GetChild( menu, tag + "Top" )
	list.bottom = Hud_GetChild( menu, tag + "Bottom" )
	list.above = above
	list.buttons = buttons
	list.scroll = scroll
	if ( Hud_HasChild( menu, "BtnUp" ) )
	{
		list.up = Hud_GetChild( menu, "BtnUp" )
		list.down = Hud_GetChild( menu, "BtnDown" )
		PartyUp_ButtonText( list.up, Localize( "#PU_ROWS_UP" ) )
		PartyUp_ButtonText( list.down, Localize( "#PU_ROWS_DOWN" ) )
		PartyUp_OnButton( list.up, UIE_CLICK, PartyUp_ListArrow )
		PartyUp_OnButton( list.down, UIE_CLICK, PartyUp_ListArrow )
	}
	file.lists.append( list )
	AddButtonEventHandler( list.top, UIE_GET_FOCUS, PartyUp_ListTop )
	AddButtonEventHandler( list.bottom, UIE_GET_FOCUS, PartyUp_ListBottom )
}

// Almost a whole page at a time: the row that was last is still there.
void function PartyUp_ListArrow( var button )
{
	foreach ( list in file.lists )
	{
		if ( list.up == button || list.down == button )
			list.scroll( ( list.buttons.len() - 1 ) * ( list.up == button ? -1 : 1 ) )
	}
}

// The two buttons are only there while there's something to scroll to.
void function PartyUp_ListArrows( var menu, bool used )
{
	array<string> names = [ "Up", "Down" ]
	foreach ( name in names )
	{
		if ( !Hud_HasChild( menu, "Btn" + name ) )
			continue
		PartyUp_ShowButton( Hud_GetChild( menu, "Btn" + name ), used )
		Hud_SetVisible( Hud_GetChild( menu, "Plate" + name ), used )
	}
}

void function PartyUp_ListTop( var spot )
{
	foreach ( list in file.lists )
	{
		if ( list.top == spot )
			Hud_SetFocused( list.scroll( -1 ) ? list.buttons[ 0 ] : list.above )
	}
}

void function PartyUp_ListBottom( var spot )
{
	foreach ( list in file.lists )
	{
		if ( list.bottom != spot )
			continue
		list.scroll( 1 )
		var last = list.above // an empty list
		foreach ( button in list.buttons )
		{
			if ( Hud_IsVisible( button ) )
				last = button
		}
		Hud_SetFocused( last )
	}
}

// Pages with a search box open with the cursor in it, and then the mouse can't highlight anything.
// So they start in the list, unless you've started typing.
void function PartyUp_StartInList( var menu, var searchBox, var firstRow )
{
	thread PartyUp_StartInListThread( menu, searchBox, firstRow )
}

void function PartyUp_StartInListThread( var menu, var searchBox, var firstRow )
{
	WaitFrame()
	if ( uiGlobal.activeMenu == menu && GetFocus() == searchBox && Hud_GetUTF8Text( searchBox ) == "" && Hud_IsVisible( firstRow ) )
		Hud_SetFocused( firstRow )
}
