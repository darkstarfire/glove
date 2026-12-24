package com.ex;

import java.util.List;

@Service
public class Sample {
    private static final int MAX = 10;
    /* bloco */
    public String ola(List<String> nomes) {
        return "oi " + nomes.size();
    }
}
