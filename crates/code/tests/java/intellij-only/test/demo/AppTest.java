package demo;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

import greet.Greeter;

class AppTest {
    @Test
    void greets() {
        assertEquals("Oi, Ana!", new Greeter("Oi").greet("Ana"));
    }
}
