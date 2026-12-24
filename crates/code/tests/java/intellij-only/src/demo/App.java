package demo;

import java.util.List;

import greet.Greeter;

public class App {
    public static void main(String[] args) {
        Greeter g = new Greeter("Olá");
        for (String n : List.of("Ana", "Bruno")) {
            System.out.println(g.greet(n));
        }
    }
}
