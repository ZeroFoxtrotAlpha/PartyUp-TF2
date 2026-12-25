untyped
// Lists whose rows have more than one text: who plays, which map, "In Use". The game's own buttons
// cover texts behind them when they light up, and texts in front of them catch the mouse. So a row
// is the game's row graphic, its texts, and a see-through button over them.

global function PartyUp_AddRow
global function PartyUp_ShowRow
global function PartyUp_DrawRows
global function PartyUp_StartInList

struct ListRow
{
	var button
	var graphic
	array<var> labels // the name first
	bool lit = false
}

struct
{
	array<ListRow> rows
} file

void function PartyUp_AddRow( var button, var graphic, array<var> labels )
{
	ListRow row
	row.button = button
	row.graphic = graphic
	row.labels = labels
	file.rows.append( row )
	AddButtonEventHandler( button, UIE_GET_FOCUS, PartyUp_RowLit )
	AddButtonEventHandler( button, UIE_LOSE_FOCUS, PartyUp_RowUnlit )
}

void function PartyUp_ShowRow( var button, bool used, string text = "" )
{
	Hud_SetVisible( button, used )
	Hud_SetEnabled( button, used )
	foreach ( row in file.rows )
	{
		if ( row.button != button )
			continue
		Hud_SetVisible( row.graphic, used )
		foreach ( label in row.labels )
			Hud_SetVisible( label, used )
		if ( used )
			Hud_SetText( row.labels[ 0 ], text )
	}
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
	foreach ( row in file.rows )
	{
		if ( row.button != button )
			continue
		row.lit = lit
		RuiSetBool( Hud_GetRui( row.graphic ), "isFocused", lit )
		foreach ( label in row.labels )
			PartyUp_RowColor( label, lit )
	}
}

void function PartyUp_RowColor( var label, bool lit )
{
	int light = lit ? 24 : 220
	Hud_SetColor( label, light, light, light, 255 )
}

// A page opened or its list changed: a row can lose the highlight without a word about it.
void function PartyUp_DrawRows()
{
	var focused = GetFocus()
	foreach ( row in file.rows )
	{
		bool lit = row.button == focused
		if ( lit != row.lit )
			PartyUp_RowDraw( row.button, lit )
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
