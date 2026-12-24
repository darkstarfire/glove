package demo;

public class Uso {
    public static void main(String[] args) {
        Pessoa p = new Pessoa("Ana", 30);
        p.setIdade(p.getIdade() + 1);
        System.out.println(p.getNome() + " " + p);
    }
}
