module gantry(input wire clk, input wire reset, output wire [2:0] red, output wire green);
    reg [2:0] phase;
    always @(posedge clk) begin
        if (reset) phase <= 0;
        else if (phase < 4) phase <= phase + 1'b1;
    end
    assign red[0] = phase >= 1 && phase < 4;
    assign red[1] = phase >= 2 && phase < 4;
    assign red[2] = phase == 3;
    assign green = phase == 4;
endmodule
