Module Championship
    Public Function Points(rank As Integer) As Integer
        If rank = 1 Then Return 25
        If rank = 2 Then Return 18
        If rank = 3 Then Return 15
        If rank = 4 Then Return 12
        Return 0
    End Function
    ' Positive if the left driver wins at the first differing countback criterion.
    Public Function Compare(a As Integer, b As Integer) As Integer
        Return a - b
    End Function
    Public Function OrderKey(rank As Integer, level As Integer) As Integer
        If level = 0 Then Return Points(rank)
        If rank = level Then Return 1
        Return 0
    End Function
    Sub Main()
        For Each name As String In {"Points", "Compare", "OrderKey"}
            IO.File.WriteAllBytes("build/" & name & ".il", GetType(Championship).GetMethod(name).GetMethodBody().GetILAsByteArray())
        Next
    End Sub
End Module
